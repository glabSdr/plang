//! Handling of `use`.
//!
//! A `.p` file is transpiled recursively and merged into the current result, at most
//! once per output. Any other file becomes an `include` directive for fasm.

use std::fs;
use std::path::{Path, PathBuf};

use super::Transpiler;

impl Transpiler<'_> {
    /// Process a `use` line, given as `include "path"`.
    pub(super) fn handle_use(&mut self, inc: &str) {
        // Extract the path from `include "path"` or `include 'path'`.
        let path_part = if inc.starts_with("include ") {
            inc["include ".len()..].trim().to_string()
        } else {
            inc.to_string()
        };
        let unquoted = path_part.trim_matches(|c| c == '\'' || c == '"');

        // Resolve the absolute path of the included file.
        let resolved_path: Option<PathBuf> = if let Some(base) = self.source_dir {
            let mut found = None;
            let mut search_dir = Some(base);
            while let Some(dir) = search_dir {
                let candidate = dir.join(unquoted);
                if candidate.exists() {
                    found = candidate.canonicalize().ok();
                    break;
                }
                search_dir = dir.parent();
            }
            found
        } else {
            let p = Path::new(unquoted);
            if p.exists() { p.canonicalize().ok() } else { None }
        };

        // Check if the file is a .p file → transpile and merge.
        let is_plang = unquoted.ends_with(".p");

        if is_plang {
            if let Some(ref abs_path) = resolved_path {
                // Deduplication: skip if already processed.
                if self.already_included.contains(abs_path) {
                    // Skip duplicate .p include.
                } else {
                    self.already_included.insert(abs_path.clone());
                    match fs::read_to_string(abs_path) {
                        Ok(dep_content) => {
                            let dep_dir = abs_path.parent().map(|p| p.to_path_buf());
                            let dep_result = Transpiler::transpile(
                                &dep_content,
                                dep_dir.as_deref(),
                                &mut self.already_included,
                            );
                            // Merge: struct defs, data, code — but NOT format/segment headers.
                            // Includes from deps are asm includes, pass them through.
                            self.includes.extend(dep_result.includes);
                            for sd in dep_result.struct_defs {
                                if !self.struct_defs.iter().any(|s| s.name == sd.name) {
                                    self.struct_defs.push(sd);
                                }
                            }
                            // Merge defines so cross-file struct field types
                            // (e.g. [u8; MEMBOX_SIZE]) resolve correctly.
                            self.defines.extend(dep_result.defines);
                            self.data_lines.extend(dep_result.data_lines);
                            self.code_lines.extend(dep_result.code_lines);
                        }
                        Err(e) => {
                            eprintln!("Warning: could not read '{}': {}", abs_path.display(), e);
                        }
                    }
                }
            } else {
                eprintln!("Warning: could not resolve plang file '{}'", unquoted);
            }
        } else {
            // Non-.p file: emit as `include` directive for fasmg.
            if let Some(abs_path) = resolved_path {
                self.includes.push(format!("include '{}'", abs_path.display()));
            } else {
                self.includes.push(format!("include '{}'", unquoted));
            }
        }
    }
}
