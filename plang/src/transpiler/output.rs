//! Final output.
//!
//! Joins the transpiled parts into one `.asm` file: includes, the ELF header, struct
//! definitions, the data segment and the code segment.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::Transpiler;
use crate::structs::definitions::StructDef;
use crate::structs::fields::final_pass_resolve_struct_fields;

/// Result of transpiling a single .p file (without the format/segment wrapper).
#[derive(Default)]
pub struct TranspileResult {
    pub includes: Vec<String>,
    pub struct_defs: Vec<StructDef>,
    pub data_lines: Vec<String>,
    pub code_lines: Vec<String>,
    pub defines: HashMap<String, String>,
}

impl TranspileResult {
    /// Merge another result into this one (for recursive `use` of .p files).
    pub fn merge(&mut self, other: TranspileResult) {
        self.includes.extend(other.includes);
        // Add struct defs that aren't already defined (by name).
        for sd in other.struct_defs {
            if !self.struct_defs.iter().any(|s| s.name == sd.name) {
                self.struct_defs.push(sd);
            }
        }
        self.data_lines.extend(other.data_lines);
        self.code_lines.extend(other.code_lines);
        self.defines.extend(other.defines);
    }
}

/// Process source text that has no base directory. Used by unit tests.
#[cfg(test)]
pub fn process_file(content: &str) -> String {
    process_file_with_base(content, None)
}

/// Process the entire .p source into .asm output.
///
/// Layout of the output:
///   1. `include` lines (from `use`)
///   2. `format ELF64 executable 3`
///   3. struct definitions
///   4. `segment readable writeable` + all non-function lines
///   5. `segment readable executable` + all function lines
pub fn process_file_with_base(content: &str, source_dir: Option<&Path>) -> String {
    let mut already_included: HashSet<PathBuf> = HashSet::new();
    let result = Transpiler::transpile(content, source_dir, &mut already_included);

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
    for sd in &result.struct_defs {
        out.push('\n');
        out.push_str(&sd.to_fasm_with_defines(&result.defines));
    }

    // 4. Data segment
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
                  result.struct_defs.len(), result.defines.len());
        for sd in &result.struct_defs {
            eprintln!("[final_pass] struct '{}' fields: {:?}",
                      sd.name,
                      sd.fields.iter().map(|f| format!("{}:{}", f.name, f.ty)).collect::<Vec<_>>()
            );
        }
        for line in &result.code_lines {
            // Final-pass safety net: resolve any remaining `reg.field[idx]` or `reg.field`
            // patterns that survived earlier passes (e.g. cross-file struct access edge cases).
            let emitted = final_pass_resolve_struct_fields(line, &result.struct_defs, &result.defines);
            if emitted != *line {
                eprintln!("[final_pass] RESOLVED: '{}' → '{}'", line.trim(), emitted.trim());
            }
            out.push_str(&emitted);
            out.push('\n');
        }
    }

    out
}
