//! Struct definitions.
//!
//! Parses `struct Name {` and its `field: type` lines, computes field offsets and
//! emits the matching fasm `struc` block.

use std::collections::HashMap;

use crate::text::is_ident;
use crate::types::{parse_array_type_with_defines, struct_field_directive_with_defines};

/// Parsed struct field.
#[derive(Clone, Debug)]
pub struct StructField {
    pub name: String,
    pub ty: String,
}

/// Parsed struct definition.
#[derive(Clone, Debug)]
pub struct StructDef {
    pub name: String,
    pub fields: Vec<StructField>,
}

impl StructDef {
    /// Emit fasmg `struc` block.
    pub fn to_fasm(&self) -> String {
        self.to_fasm_with_defines(&HashMap::new())
    }

    pub fn to_fasm_with_defines(&self, defines: &HashMap<String, String>) -> String {
        let mut out = format!("struc {}\n", self.name);
        out.push_str("    label .\n");
        for f in &self.fields {
            if let Some(arr) = parse_array_type_with_defines(&f.ty, defines) {
                // Array field: `.buf db 1024 dup ?`
                out.push_str(&format!("    .{} {} {} dup ?\n", f.name, arr.directive, arr.count));
            } else if let Some((directive, _)) = struct_field_directive_with_defines(&f.ty, defines) {
                out.push_str(&format!("    .{} {} ?\n", f.name, directive));
            }
        }
        out.push_str("end struc\n");
        out
    }

    /// Compute byte offset of a field within the struct.
    pub fn field_offset(&self, field_name: &str) -> Option<usize> {
        self.field_offset_with_defines(field_name, &HashMap::new())
    }

    pub fn field_offset_with_defines(&self, field_name: &str, defines: &HashMap<String, String>) -> Option<usize> {
        let mut offset = 0;
        for f in &self.fields {
            if f.name == field_name {
                return Some(offset);
            }
            if let Some((_, size)) = struct_field_directive_with_defines(&f.ty, defines) {
                offset += size;
            }
        }
        None
    }
}

/// Try to parse a struct opening line: `struct Name {`
pub fn parse_struct_open(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("struct ")?;
    let rest = rest.trim();
    let name = rest.strip_suffix('{')?;
    let name = name.trim();
    if !name.is_empty() && name.chars().all(|c| is_ident(c)) {
        Some(name.to_string())
    } else {
        None
    }
}

/// Try to parse a struct field line: `name: type`
pub fn parse_struct_field(line: &str) -> Option<StructField> {
    parse_struct_field_with_defines(line, &HashMap::new())
}

pub fn parse_struct_field_with_defines(line: &str, defines: &HashMap<String, String>) -> Option<StructField> {
    let trimmed = line.trim();
    let colon_pos = trimmed.find(':')?;
    let name = trimmed[..colon_pos].trim().to_string();
    if name.is_empty() { return None; }
    let ty = trimmed[colon_pos + 1..].trim().trim_end_matches(',').trim().to_string();
    if ty.is_empty() { return None; }
    // Basic type validation: must look like a known primitive, &str, or array [T; N].
    // We do NOT reject the field when a define constant can't be resolved yet —
    // the field must stay in the struct so inject_methods can replace `self.field`.
    // Offset/size computation handles unresolved types gracefully (defaults to 8).
    let is_known_base = matches!(ty.as_str(),
        "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "i64" | "u64" | "&str"
    );
    let is_array = ty.starts_with('[') && ty.ends_with(']') && ty.contains(';');
    if !is_known_base && !is_array {
        // Try to resolve with defines — if still unknown, skip.
        if struct_field_directive_with_defines(&ty, defines).is_none() {
            return None;
        }
    }
    Some(StructField { name, ty })
}
