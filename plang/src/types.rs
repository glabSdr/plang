//! Type sizes and `define` constants.
//!
//! Translates plang types (`u8`, `i64`, `&str`, `[u8; 1024]`) into fasm data
//! directives and byte sizes. Array lengths may refer to `define` constants.

use std::collections::HashMap;

/// Map a plang type to a fasmg data directive for struct fields.
/// Returns the directive and the size in bytes.
pub fn struct_field_directive(ty: &str) -> Option<(&'static str, usize)> {
    struct_field_directive_with_defines(ty, &HashMap::new())
}

pub fn struct_field_directive_with_defines(ty: &str, defines: &HashMap<String, String>) -> Option<(&'static str, usize)> {
    match ty {
        "i8"  | "u8"  => Some(("db", 1)),
        "i16" | "u16" => Some(("dw", 2)),
        "i32" | "u32" => Some(("dd", 4)),
        "i64" | "u64" => Some(("dq", 8)),
        "&str"         => Some(("dq", 8)), // pointer
        _ => {
            // Check for array type: [u8; 1024]
            if let Some(arr) = parse_array_type_with_defines(ty, defines) {
                Some((arr.directive, arr.element_size * arr.count))
            } else {
                None
            }
        }
    }
}

/// Get element size for a struct field type, with fallback to base-type parsing for arrays
/// when defines can't resolve the count.
pub fn resolve_elem_size(ty: &str, defines: &HashMap<String, String>) -> usize {
    match struct_field_directive_with_defines(ty, defines) {
        Some(("db", _)) => 1,
        Some(("dw", _)) => 2,
        Some(("dd", _)) => 4,
        Some(("dq", _)) => 8,
        _ => array_element_info(ty).map(|(_, s)| s).unwrap_or(8),
    }
}

/// Extract element size from an array type like `[u8; WHATEVER]` without resolving count.
/// Returns the directive and element size based on the base type alone.
pub fn array_element_info(ty: &str) -> Option<(&'static str, usize)> {
    let trimmed = ty.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let semi_pos = inner.find(';')?;
    let elem_type = inner[..semi_pos].trim();
    match elem_type {
        "i8"  | "u8"  => Some(("db", 1)),
        "i16" | "u16" => Some(("dw", 2)),
        "i32" | "u32" => Some(("dd", 4)),
        "i64" | "u64" => Some(("dq", 8)),
        _ => None,
    }
}

/// Parsed array type: `[u8; 1024]` → element_type="u8", count=1024
#[derive(Clone, Debug)]
pub struct ArrayType {
    pub element_type: String,
    pub directive: &'static str,
    pub element_size: usize,
    pub count: usize,
}

/// Collect `define NAME VALUE` constants from source for use in struct parsing.
pub fn collect_defines(source: &str) -> HashMap<String, String> {
    let mut defines = HashMap::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("define ") {
            let parts: Vec<&str> = rest.splitn(2, char::is_whitespace).collect();
            if parts.len() == 2 {
                defines.insert(parts[0].trim().to_string(), parts[1].trim().to_string());
            }
        }
    }
    defines
}

/// Parse array type syntax: `[u8; 1024]` → ArrayType
/// Also resolves define constants in the count position (e.g., `[u8; MEMBOX_SIZE]`).
pub fn parse_array_type(ty: &str) -> Option<ArrayType> {
    parse_array_type_with_defines(ty, &HashMap::new())
}

pub fn parse_array_type_with_defines(ty: &str, defines: &HashMap<String, String>) -> Option<ArrayType> {
    let trimmed = ty.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1]; // "u8; 1024"
    let semi_pos = inner.find(';')?;
    let elem_type = inner[..semi_pos].trim();
    let count_str = inner[semi_pos + 1..].trim();
    // Try parsing as number first, then resolve defines.
    let count: usize = if let Ok(n) = count_str.parse() {
        n
    } else if let Some(val) = defines.get(count_str) {
        val.parse().ok()?
    } else {
        return None;
    };
    if count == 0 { return None; }

    let (directive, element_size) = match elem_type {
        "i8"  | "u8"  => ("db", 1),
        "i16" | "u16" => ("dw", 2),
        "i32" | "u32" => ("dd", 4),
        "i64" | "u64" => ("dq", 8),
        _ => return None,
    };

    Some(ArrayType {
        element_type: elem_type.to_string(),
        directive,
        element_size,
        count,
    })
}
