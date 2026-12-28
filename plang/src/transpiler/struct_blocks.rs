//! Multi-line struct blocks.
//!
//! Collects the fields of `struct Name { ... }` and the values of
//! `let name: Name { ... }`. Values become data lines at global scope and `mov`
//! instructions inside a function.

use super::new_instances::error_line;
use super::string_lengths::insert_length_constant;
use super::Transpiler;
use crate::data::process_string_escapes;
use crate::lowering::declarations::parse_len_method;
use crate::registers::{rename_args, rename_registers};
use crate::structs::definitions::{parse_struct_field_with_defines, StructDef};
use crate::text::split_comment;

impl Transpiler<'_> {
    /// Handle a line inside `struct Name { ... }`.
    pub(super) fn handle_struct_definition(&mut self, line: &str) -> bool {
        if self.in_struct {
            let trimmed = line.trim();
            if trimmed == "}" {
                // The first definition of a name is used, also between files.
                if !self.shared.struct_defs.iter().any(|s| s.name == self.current_struct_name) {
                    self.shared.struct_defs.push(StructDef {
                        name: self.current_struct_name.clone(),
                        fields: self.current_struct_fields.clone(),
                    });
                }
                self.in_struct = false;
                self.current_struct_name.clear();
                self.current_struct_fields.clear();
                return true;
            }
            // Skip empty lines inside struct definition.
            if trimmed.is_empty() { return true; }
            // Strip comments from field line.
            let (field_code, _) = split_comment(trimmed);
            if let Some(field) = parse_struct_field_with_defines(field_code, &self.shared.defines) {
                self.current_struct_fields.push(field);
            } else if !field_code.trim().is_empty() {
                // Without the field, every use of it would fail with an unrelated message.
                let message = format!("struct {}: unknown field type in: {}", self.current_struct_name, field_code.trim());
                self.data_lines.push(error_line(&message));
            }
            return true;
        }

        false
    }

    /// Handle a line inside a struct literal: `field: value` or the closing `}`.
    pub(super) fn handle_struct_init(&mut self, line: &str) -> bool {
        if !self.in_struct_init {
            return false;
        }

        let (field_code, _) = split_comment(line);
        let trimmed = field_code.trim();
        if trimmed == "}" {
            let fields = std::mem::take(&mut self.struct_init_fields);
            if self.in_constructor_literal {
                self.emit_constructor_literal(&fields);
            } else if self.in_function {
                self.emit_local_struct_init(&fields);
            } else {
                self.emit_global_struct_init(&fields);
            }
            self.in_struct_init = false;
            self.in_constructor_literal = false;
            return true;
        }

        // Parse field initializer: `field_name: value` or `field_name: value,`
        if let Some((name, value)) = trimmed.split_once(':') {
            let name = name.trim();
            let value = value.trim().trim_end_matches(',').trim();
            if !name.is_empty() && !value.is_empty() {
                self.struct_init_fields.push((name.to_string(), value.to_string()));
            }
        }
        true
    }

    /// Global scope: emit initialized data directly in the data segment.
    ///
    /// Instead of `origin Point` + mov instructions, generate:
    ///   origin.x dq 0
    ///   origin.y dq 0
    /// This avoids needing code to initialize static data.
    fn emit_global_struct_init(&mut self, fields: &[(String, String)]) {
        // Remove the uninitialized `name Type` line pushed when the literal was opened.
        let uninit_line = format!("{} {}", self.struct_init_name, self.struct_init_type);
        self.data_lines.retain(|l| l.trim() != uninit_line.trim());

        for (field_name, raw_value) in fields {
            let directive = self.field_directive(&self.struct_init_type, field_name);
            let value = self.struct_init_value(raw_value);
            self.data_lines.push(format!("{}.{} {} {}", self.struct_init_name, field_name, directive, value));
        }
    }

    /// Function scope: emit mov instructions.
    fn emit_local_struct_init(&mut self, fields: &[(String, String)]) {
        let rename_map = self.rename_map();
        for (field_name, raw_value) in fields {
            let is_generated = parse_len_method(raw_value).is_some() || is_string_reference(raw_value);
            let mut value = self.struct_init_value(raw_value);
            if !is_generated {
                value = rename_args(&value, &rename_map);
            }
            let mov_line = format!("    mov qword [{}.{}], {}", self.struct_init_name, field_name, value);
            self.code_lines.push(rename_registers(&mov_line));
        }
    }

    /// Convert a field value to a fasm operand. `name.len()` and `&"string"` also
    /// add the length constant or the string itself to the data segment.
    pub(super) fn struct_init_value(&mut self, raw_value: &str) -> String {
        let value = raw_value.trim();

        // `.len()` method.
        if let Some(source) = parse_len_method(value) {
            return insert_length_constant(&mut self.data_lines, source);
        }

        // `&"string"` — anonymous string literal.
        if is_string_reference(value) {
            let string_content = &value[2..value.len() - 1];
            let label = format!("__anon_str_{}", self.shared.anon_str_counter);
            self.shared.anon_str_counter += 1;
            let escaped = process_string_escapes(&format!(" '{}'", string_content));
            self.data_lines.push(format!("{} db{}", label, escaped));
            return label;
        }

        // `&var` — address of variable; in fasm a label already is its address.
        value.strip_prefix('&').unwrap_or(value).to_string()
    }
}

/// Returns true for `&"string"`.
pub(super) fn is_string_reference(value: &str) -> bool {
    value.starts_with("&\"") && value.ends_with('"')
}
