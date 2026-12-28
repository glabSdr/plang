//! Struct field access.
//!
//! Replaces `field`, `field[i]`, `reg.field` and `reg.field[i]` with memory operands
//! of the form `[register + offset]`, using the offsets of the struct definition.

use std::collections::HashMap;

use crate::structs::definitions::StructDef;
use crate::text::{find_keyword, word_replace};
use crate::types::resolve_elem_size;

/// Replace bare struct field names with `[register + offset]` memory accesses.
/// `struct_params` maps (register_name, struct_type_name) for pointer params.
pub fn replace_struct_fields(
    line: &str,
    struct_params: &[(String, String)],
    struct_defs: &[StructDef],
    defines: &HashMap<String, String>,
) -> String {
    if struct_params.is_empty() {
        return line.to_string();
    }

    let mut result = line.to_string();
    for (reg, struct_name) in struct_params {
        if let Some(sdef) = struct_defs.iter().find(|s| s.name == *struct_name) {
            for field in &sdef.fields {
                if let Some(offset) = sdef.field_offset_with_defines(&field.name, defines) {
                    // Handle `__self_field[index]` first (collision-safe prefix from inject_methods).
                    let self_field_bracket = format!("__self_{}[", field.name);
                    if result.contains(&self_field_bracket) {
                        let elem_size = resolve_elem_size(&field.ty, defines);
                        loop {
                            let fb = format!("__self_{}[", field.name);
                            if let Some(start) = result.find(&fb) {
                                let after_bracket = start + fb.len();
                                if let Some(close_rel) = result[after_bracket..].find(']') {
                                    let close = after_bracket + close_rel;
                                    let idx_expr = result[after_bracket..close].trim().to_string();
                                    let replacement = if elem_size == 1 {
                                        if offset == 0 {
                                            format!("byte [{} + {}]", reg, idx_expr)
                                        } else {
                                            format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                        }
                                    } else {
                                        if offset == 0 {
                                            format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                        } else {
                                            format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                        }
                                    };
                                    result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                    }

                    // Handle `__self_field` → `[reg + offset]` (collision-safe field access).
                    let self_field = format!("__self_{}", field.name);
                    if find_keyword(&result, &self_field).is_some() {
                        let replacement = if offset == 0 {
                            format!("[{}]", reg)
                        } else {
                            format!("[{} + {}]", reg, offset)
                        };
                        result = word_replace(&result, &self_field, &replacement);
                    }

                    // Handle `reg.field[idx]` and `reg.field` patterns first.
                    // These survive when inject_methods couldn't resolve self.field
                    // (e.g. struct defined in a different file via `use`).
                    // Replace `reg.field[idx]` → `byte [reg + offset + idx]` (etc.)
                    // and `reg.field` → `[reg + offset]`.
                    let dot_field_bracket = format!("{}.{}[", reg, field.name);
                    while result.contains(&dot_field_bracket) {
                        let elem_size = resolve_elem_size(&field.ty, defines);
                        if let Some(start) = result.find(&dot_field_bracket) {
                            let after_bracket = start + dot_field_bracket.len();
                            if let Some(close_rel) = result[after_bracket..].find(']') {
                                let close = after_bracket + close_rel;
                                let idx_expr = result[after_bracket..close].trim().to_string();
                                let replacement = if elem_size == 1 {
                                    if offset == 0 {
                                        format!("byte [{} + {}]", reg, idx_expr)
                                    } else {
                                        format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                    }
                                } else {
                                    if offset == 0 {
                                        format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                    } else {
                                        format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                    }
                                };
                                result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    // Handle `reg.field` (non-indexed dot access).
                    let dot_field = format!("{}.{}", reg, field.name);
                    if find_keyword(&result, &dot_field).is_some() {
                        let replacement = if offset == 0 {
                            format!("[{}]", reg)
                        } else {
                            format!("[{} + {}]", reg, offset)
                        };
                        result = word_replace(&result, &dot_field, &replacement);
                    }

                    // Also handle bare field name (for backward compatibility with
                    // non-method struct access via &StructType parameters, and
                    // non-colliding self.field names that inject_methods stripped to bare names).
                    // Only replace if the field name actually appears as a word.
                    if find_keyword(&result, &field.name).is_none() {
                        continue;
                    }

                    // Check if field is used with array indexing: `field[index]`
                    // For array fields, `field[idx]` → `[reg + offset + idx]` (for u8)
                    // or `[reg + offset + idx*elem_size]` (for wider types).
                    let field_bracket = format!("{}[", field.name);
                    if result.contains(&field_bracket) {
                        // Determine element size from field type.
                        let elem_size = resolve_elem_size(&field.ty, defines);

                        // Replace all occurrences of `field[idx]`
                        loop {
                            let fb = format!("{}[", field.name);
                            if let Some(start) = result.find(&fb) {
                                let after_bracket = start + fb.len();
                                if let Some(close_rel) = result[after_bracket..].find(']') {
                                    let close = after_bracket + close_rel;
                                    let idx_expr = result[after_bracket..close].trim().to_string();

                                    let replacement = if elem_size == 1 {
                                        if offset == 0 {
                                            format!("byte [{} + {}]", reg, idx_expr)
                                        } else {
                                            format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                        }
                                    } else {
                                        if offset == 0 {
                                            format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                        } else {
                                            format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                        }
                                    };

                                    result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }

                        // Don't do the normal replacement for this field if we handled indexing.
                        if find_keyword(&result, &field.name).is_none() {
                            continue;
                        }
                    }

                    let replacement = if offset == 0 {
                        format!("[{}]", reg)
                    } else {
                        format!("[{} + {}]", reg, offset)
                    };
                    result = word_replace(&result, &field.name, &replacement);
                }
            }
        }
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
                    // Handle `reg.field[idx]`
                    let dot_field_bracket = format!("{}.{}[", reg, field.name);
                    while result.contains(&dot_field_bracket) {
                        if let Some(start) = result.find(&dot_field_bracket) {
                            let after_bracket = start + dot_field_bracket.len();
                            if let Some(close_rel) = result[after_bracket..].find(']') {
                                let close = after_bracket + close_rel;
                                let idx_expr = result[after_bracket..close].trim().to_string();
                                let replacement = if elem_size == 1 {
                                    if offset == 0 {
                                        format!("byte [{} + {}]", reg, idx_expr)
                                    } else {
                                        format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                    }
                                } else {
                                    if offset == 0 {
                                        format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                    } else {
                                        format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                    }
                                };
                                result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }

                    // Handle `reg.field` (non-indexed)
                    let dot_field = format!("{}.{}", reg, field.name);
                    if find_keyword(&result, &dot_field).is_some() {
                        let replacement = if offset == 0 {
                            format!("[{}]", reg)
                        } else {
                            format!("[{} + {}]", reg, offset)
                        };
                        result = word_replace(&result, &dot_field, &replacement);
                    }
                }
            }
        }
    }

    result
}
