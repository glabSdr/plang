//! Struct pre-scan.
//!
//! Collects struct definitions and `define` constants before the main pass, also
//! from files included with `use "file.p"`. This lets methods refer to fields of
//! structs that are defined later or in another file.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::structs::definitions::{parse_struct_field_with_defines, parse_struct_open, StructDef};
use crate::text::split_comment;
use crate::types::collect_defines;

/// Quick pre-scan for struct definitions to get field info before the main pass.
pub fn prescan_struct_defs(source: &str) -> Vec<StructDef> {
    prescan_struct_defs_with_defines(source, &HashMap::new())
}

pub fn prescan_struct_defs_with_defines(source: &str, defines: &HashMap<String, String>) -> Vec<StructDef> {
    let mut defs = Vec::new();
    let mut in_struct = false;
    let mut name = String::new();
    let mut fields = Vec::new();

    for line in source.lines() {
        let trimmed = line.trim();
        if in_struct {
            if trimmed == "}" {
                defs.push(StructDef { name: name.clone(), fields: fields.clone() });
                in_struct = false;
                name.clear();
                fields.clear();
                continue;
            }
            if trimmed.is_empty() { continue; }
            let (field_code, _) = split_comment(trimmed);
            if let Some(field) = parse_struct_field_with_defines(field_code, defines) {
                fields.push(field);
            }
            continue;
        }
        if let Some(sname) = parse_struct_open(line) {
            in_struct = true;
            name = sname;
            fields.clear();
        }
    }

    defs
}

/// Pre-scan `use "file.p"` directives in `content` and collect struct definitions
/// and define constants from those files. This runs BEFORE inject_methods_as_functions
/// so that self.field resolution works for structs defined in other files.
pub fn prescan_use_files_for_structs(
    content: &str,
    source_dir: Option<&Path>,
    structs: &mut Vec<StructDef>,
    defines: &mut HashMap<String, String>,
) {
    for line in content.lines() {
        let trimmed = line.trim();
        // Match `use "file.p"` or `use 'file.p'`
        let path_str = if let Some(rest) = trimmed.strip_prefix("use ") {
            let rest = rest.trim();
            if (rest.starts_with('"') && rest.ends_with('"'))
                || (rest.starts_with('\'') && rest.ends_with('\''))
            {
                Some(&rest[1..rest.len() - 1])
            } else {
                None
            }
        } else {
            None
        };

        if let Some(path_str) = path_str {
            if !path_str.ends_with(".p") {
                continue;
            }
            // Resolve relative to source_dir.
            let resolved = if let Some(dir) = source_dir {
                dir.join(path_str)
            } else {
                PathBuf::from(path_str)
            };
            if let Ok(dep_content) = fs::read_to_string(&resolved) {
                // Collect defines from the included file.
                let dep_defines = collect_defines(&dep_content);
                // Merge defines so struct field types (e.g. [u8; MEMBOX_SIZE]) resolve.
                let mut merged_defines = defines.clone();
                merged_defines.extend(dep_defines.clone());
                defines.extend(dep_defines);
                // Scan for struct definitions using merged defines.
                let dep_structs = prescan_struct_defs_with_defines(&dep_content, &merged_defines);
                for sd in dep_structs {
                    if !structs.iter().any(|s| s.name == sd.name) {
                        structs.push(sd);
                    }
                }
                // Recursively scan use'd files in the dependency.
                let dep_dir = resolved.parent().map(|p| p.to_path_buf());
                prescan_use_files_for_structs(&dep_content, dep_dir.as_deref(), structs, defines);
            }
        }
    }
}
