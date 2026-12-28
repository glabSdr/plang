//! Struct field access.
//!
//! Replaces `field`, `field[i]`, `reg.field` and `reg.field[i]` with memory operands
//! of the form `[register + offset]`, using the offsets of the struct definition.

use std::collections::HashMap;

use crate::structs::definitions::StructDef;
use crate::text::{is_after_dot, is_quoted, is_word_boundary};
use crate::types::resolve_elem_size;

/// Replace the fields of struct pointers with `[register + offset]` memory accesses.
/// `struct_params` maps (register_name, struct_type_name) for pointer arguments; their
/// fields may also be written without the pointer. `struct_locals` does the same for
/// pointers in locals, whose fields always need the pointer.
pub fn replace_struct_fields(
    line: &str,
    struct_params: &[(String, String)],
    struct_locals: &[(String, String)],
    struct_defs: &[StructDef],
    defines: &HashMap<String, String>,
) -> String {
    let mut result = line.to_string();
    let params = struct_params.iter().map(|pointer| (pointer, true));
    let locals = struct_locals.iter().map(|pointer| (pointer, false));
    for ((reg, struct_name), allow_bare) in params.chain(locals) {
        let Some(sdef) = struct_defs.iter().find(|s| s.name == *struct_name) else {
            continue;
        };
        for field in &sdef.fields {
            let Some(offset) = sdef.field_offset_with_defines(&field.name, defines) else {
                continue;
            };
            let elem_size = resolve_elem_size(&field.ty, defines);
            result = replace_access(&result, &format!("{}.{}", reg, field.name), reg, offset, elem_size);
            if allow_bare {
                // `self.field` arrives as `__self_field`, see inject_methods_as_functions.
                result = replace_access(&result, &format!("__self_{}", field.name), reg, offset, elem_size);
                result = replace_access(&result, &field.name, reg, offset, elem_size);
            }
        }
    }
    result
}

/// Replace every `name` and `name[index]` in `line` with a memory operand. `name` must
/// be a whole word that does not follow a dot: `other.name` is a field of `other`.
/// Text in quotes stays unchanged.
fn replace_access(line: &str, name: &str, reg: &str, offset: usize, elem_size: usize) -> String {
    let base = if offset == 0 { reg.to_string() } else { format!("{} + {}", reg, offset) };
    let mut result = line.to_string();
    let mut from = 0;
    while let Some(found) = result[from..].find(name) {
        let start = from + found;
        let end = start + name.len();
        if !is_word_boundary(&result, start, end) || is_after_dot(&result, start) || is_quoted(&result, start) {
            from = end;
            continue;
        }

        let index = result[end..].strip_prefix('[').and_then(|rest| rest.split_once(']'));
        let (head, tail, rest) = match index {
            Some((index, rest)) if elem_size == 1 => {
                (format!("byte [{} + ", base), format!("{}]", index.trim()), rest)
            }
            Some((index, rest)) => {
                (format!("[{} + ", base), format!("{}*{}]", index.trim(), elem_size), rest)
            }
            None => (format!("[{}]", base), String::new(), &result[end..]),
        };
        // The index may contain fields too, so the search goes on inside of it.
        from = start + head.len();
        result = format!("{}{}{}{}", &result[..start], head, tail, rest);
    }
    result
}

/// Final-pass safety net: resolve any remaining `register.field[idx]` or `register.field`
/// patterns in emitted code lines. This catches cases where `replace_struct_fields` couldn't
/// run (e.g. struct not yet in struct_defs when method was processed, or cross-file edge cases).
/// Hardware register names: rax, rbx, rcx, rdx, rsi, rdi, rbp, rsp, r8-r15.
pub fn final_pass_resolve_struct_fields(
    line: &str,
    struct_defs: &[StructDef],
    defines: &HashMap<String, String>,
) -> String {
    const HW_REGS: &[&str] = &[
        "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp",
        "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
    ];

    let mut result = line.to_string();
    for sdef in struct_defs {
        for field in &sdef.fields {
            if let Some(offset) = sdef.field_offset_with_defines(&field.name, defines) {
                let elem_size = resolve_elem_size(&field.ty, defines);
                for reg in HW_REGS {
                    result = replace_access(&result, &format!("{}.{}", reg, field.name), reg, offset, elem_size);
                }
            }
        }
    }
    result
}
