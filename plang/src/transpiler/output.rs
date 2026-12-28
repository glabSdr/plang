//! Final output.
//!
//! Joins the transpiled parts into one `.asm` file: includes, the ELF header, struct
//! definitions, the data segment and the code segment.

use std::path::Path;

use super::new_instances::{constructor_function, error_line, Constructor};
use super::{Shared, Transpiler};
use crate::structs::definitions::StructDef;
use crate::types::struct_field_directive_with_defines;
use crate::structs::fields::final_pass_resolve_struct_fields;

/// Data and code of a single .p file and the files it uses (without the format/segment wrapper).
#[derive(Default)]
pub struct TranspileResult {
    pub includes: Vec<String>,
    pub data_lines: Vec<String>,
    pub instance_lines: Vec<String>,
    pub static_inits: Vec<String>,
    pub constructors: Vec<Constructor>,
    pub code_lines: Vec<String>,
}

/// Process source text that has no base directory. Used by unit tests.
#[cfg(test)]
pub fn process_file(content: &str) -> String {
    process_file_with_base(content, None)
}

/// Insert the constructor calls of static instances at the beginning of `_start` and
/// add the constructors that are used.
fn add_static_initialization(result: &mut TranspileResult) {
    let calls = std::mem::take(&mut result.static_inits);

    // A constructor may also be called as an ordinary function.
    let is_called = |constructor: &Constructor| {
        let call = format!("call {}", constructor_function(&constructor.struct_name));
        calls.iter()
            .chain(&result.code_lines)
            .chain(result.constructors.iter().flat_map(|c| &c.code))
            .any(|line| line.trim() == call)
    };
    let used: Vec<String> = result.constructors.iter()
        .filter(|c| is_called(c))
        .flat_map(|c| c.code.iter().cloned())
        .collect();
    result.code_lines.extend(used);

    if calls.is_empty() {
        return;
    }
    match result.code_lines.iter().position(|line| line.starts_with("entry _start")) {
        Some(start) => {
            result.code_lines.splice(start + 1..start + 1, calls);
        }
        None => eprintln!("Warning: static instances are not initialized, there is no 'main'"),
    }
}

/// Stop the assembler with a message at calls of a `new` that does not exist.
fn report_missing_constructors(code_lines: &mut Vec<String>, struct_defs: &[StructDef]) {
    for definition in struct_defs {
        let function = constructor_function(&definition.name);
        let label = format!("{}:", function);
        if code_lines.iter().any(|line| line.starts_with(&label)) {
            continue;
        }
        let call = format!("call {}", function);
        if let Some(position) = code_lines.iter().position(|line| line.trim() == call) {
            code_lines.insert(position, error_line(&format!("{} has no constructor new", definition.name)));
        }
    }
}

/// Process the entire .p source into .asm output.
///
/// Layout of the output:
///   1. `include` lines (from `use`)
///   2. `format ELF64 executable 3`
///   3. struct definitions
///   4. `segment readable writeable` + all non-function lines, then the static
///      instances created with `Name.new(args)`
///   5. `segment readable executable` + all function lines; `_start` begins with the
///      constructor calls of the static instances
pub fn process_file_with_base(content: &str, source_dir: Option<&Path>) -> String {
    let mut shared = Shared::default();
    let mut result = Transpiler::transpile(content, source_dir, &mut shared);
    add_static_initialization(&mut result);
    report_missing_constructors(&mut result.code_lines, &shared.struct_defs);

    let mut out = String::new();

    // 1. Includes (only non-.p asm includes)
    for inc in &result.includes {
        out.push_str(inc);
        out.push('\n');
    }
    if !result.includes.is_empty() {
        out.push('\n');
    }

    // 2. Format
    out.push_str("format ELF64 executable 3\n");

    // 3. Struct definitions
    for sd in &shared.struct_defs {
        out.push('\n');
        out.push_str(&sd.to_fasm_with_defines(&shared.defines));
        for field in &sd.fields {
            if struct_field_directive_with_defines(&field.ty, &shared.defines).is_none() {
                let message = format!(
                    "struct {}: the array length of field {} is not a number or a known define: {}",
                    sd.name, field.name, field.ty
                );
                out.push_str(&error_line(&message));
                out.push('\n');
            }
        }
    }

    // 4. Data segment
    // Instances come last: reserved memory at the end takes no space in the file.
    result.data_lines.append(&mut result.instance_lines);
    let has_data = result.data_lines.iter().any(|l| !l.trim().is_empty());
    if has_data {
        out.push_str("\nsegment readable writeable\n");
        for line in &result.data_lines {
            out.push_str(line);
            out.push('\n');
        }
    }

    // 5. Code segment
    if !result.code_lines.is_empty() {
        out.push_str("\nsegment readable executable\n");
        // Debug: show struct_defs available for final pass
        eprintln!("[final_pass] {} struct defs, {} defines available",
                  shared.struct_defs.len(), shared.defines.len());
        for sd in &shared.struct_defs {
            eprintln!("[final_pass] struct '{}' fields: {:?}",
                      sd.name,
                      sd.fields.iter().map(|f| format!("{}:{}", f.name, f.ty)).collect::<Vec<_>>()
            );
        }
        for line in &result.code_lines {
            // Final-pass safety net: resolve any remaining `reg.field[idx]` or `reg.field`
            // patterns that survived earlier passes (e.g. cross-file struct access edge cases).
            let emitted = final_pass_resolve_struct_fields(line, &shared.struct_defs, &shared.defines);
            if emitted != *line {
                eprintln!("[final_pass] RESOLVED: '{}' → '{}'", line.trim(), emitted.trim());
            }
            out.push_str(&emitted);
            out.push('\n');
        }
    }

    out
}
