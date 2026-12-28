//! Generation of data segment lines.
//!
//! Turns typed values into `db`/`dw`/`dd`/`dq` lines, processes string escapes such
//! as `\n`, and emits initialized or reserved arrays.

use crate::text::find_keyword;
use crate::types::ArrayType;

/// Data type keyword mappings.
/// `(keyword, fasm_directive, append_suffix)`
/// `append_suffix` is added after the value (e.g. `, 13, 10` for str → CRLF).
pub const DATA_TYPE_MAP: &[(&str, &str, &str)] = &[
    ("str", "db", ""),
    ("i8",  "db", ""),
    ("u8",  "db", ""),
    ("i16", "dw", ""),
    ("u16", "dw", ""),
    ("i32", "dd", ""),
    ("u32", "dd", ""),
    ("i64", "dq", ""),
    ("u64", "dq", ""),
];

/// Transform Rust-like data types into fasm directives.
///
///   `msg str 'Hello'`   →  `msg db 'Hello'`
///   `    i64 10`         →  `    dq 10`
///   `count u32 0`        →  `count dd 0`
pub fn transform_data_types(code: &str) -> String {
    for &(keyword, directive, suffix) in DATA_TYPE_MAP {
        if let Some(pos) = find_keyword(code, keyword) {
            let before = &code[..pos];       // label + whitespace (or just indent)
            let after  = &code[pos + keyword.len()..]; // space + value(s) + trailing ws
            let value_end = after.trim_end().len();
            let value_part = &after[..value_end];   // " 'Hello'"
            let trail = &after[value_end..];         // trailing whitespace before comment

            // For strings, process escape sequences like \n, \t, etc.
            if keyword == "str" {
                let processed = process_string_escapes(value_part);
                return format!("{}{}{}{}{}", before, directive, processed, suffix, trail);
            }

            return format!("{}{}{}{}{}", before, directive, value_part, suffix, trail);
        }
    }
    code.to_string()
}

/// Process escape sequences in a string literal value part (e.g. ` 'Hello\n'`).
/// Converts `\n` → `, 10, '`, `\t` → `, 9, '`, `\r` → `, 13, '`, `\\` → `\`,
/// `\0` → `, 0, '`.
/// Returns the transformed value with fasmg-compatible byte insertions.
pub fn process_string_escapes(value_part: &str) -> String {
    // Find the opening quote
    let trimmed = value_part.trim();
    if !trimmed.starts_with('\'') && !trimmed.starts_with('"') {
        return value_part.to_string();
    }
    let quote_char = trimmed.as_bytes()[0] as char;
    let leading_space = &value_part[..value_part.len() - value_part.trim_start().len()];

    // Strip outer quotes
    let inner = &trimmed[1..trimmed.len()-1];

    // Build the result by processing escape sequences
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = inner.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(&next) = chars.peek() {
                match next {
                    'n' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("10".to_string());
                    }
                    't' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("9".to_string());
                    }
                    'r' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("13".to_string());
                    }
                    '0' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("0".to_string());
                    }
                    '\\' => {
                        chars.next();
                        current.push('\\');
                    }
                    '\'' => {
                        chars.next();
                        current.push('\'');
                    }
                    _ => {
                        current.push('\\');
                    }
                }
            } else {
                current.push('\\');
            }
        } else {
            current.push(ch);
        }
    }

    if !current.is_empty() {
        parts.push(format!("'{}'", current));
    }

    if parts.is_empty() {
        return format!("{}{}", leading_space, "''");
    }

    format!("{}{}", leading_space, parts.join(", "))
}

/// Convert outer double quotes to single quotes: `"Hello"` → `'Hello'`.
/// Non-quoted values pass through unchanged.
pub fn double_to_single_quotes(s: &str) -> String {
    if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        format!("'{}'", &s[1..s.len() - 1])
    } else {
        s.to_string()
    }
}

/// Parse array initializer: `[0; 1024]` → Some((fill_value, count))
pub fn parse_array_init(value: &str) -> Option<(String, usize)> {
    let trimmed = value.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1]; // "0; 1024"
    let semi_pos = inner.find(';')?;
    let fill = inner[..semi_pos].trim().to_string();
    let count_str = inner[semi_pos + 1..].trim();
    let count: usize = count_str.parse().ok()?;
    if count == 0 { return None; }
    Some((fill, count))
}

/// Convert array init value like `[0; 1024]` to fasmg `1024 dup(0)`.
/// If the value isn't an array init, return it as-is.
pub fn convert_array_init_value(value: &str, _directive: &str) -> String {
    let v = value.trim();
    if v.starts_with('[') && v.ends_with(']') {
        let inner = v[1..v.len()-1].trim();
        if let Some(semi) = inner.find(';') {
            let fill = inner[..semi].trim();
            let count = inner[semi+1..].trim();
            return format!("{} dup({})", count, fill);
        }
    }
    value.to_string()
}

/// Generate fasmg data line for an array declaration.
/// `let buf: [u8; 1024] = [0; 1024]` → `buf db 1024 dup(0)`
/// `let buf: [u8; 1024]` (no value) → `buf rb 1024`
pub fn emit_array_data(name: &str, arr: &ArrayType, raw_value: &str) -> String {
    if raw_value.is_empty() {
        // Uninitialized: reserve bytes
        let reserve = match arr.directive {
            "db" => "rb",
            "dw" => "rw",
            "dd" => "rd",
            "dq" => "rq",
            _ => "rb",
        };
        format!("{} {} {}", name, reserve, arr.count)
    } else if let Some((fill, _count)) = parse_array_init(raw_value) {
        // Initialized: `db N dup(fill)`
        if fill == "0" {
            format!("{} {} {} dup(0)", name, arr.directive, arr.count)
        } else {
            format!("{} {} {} dup({})", name, arr.directive, arr.count, fill)
        }
    } else {
        // Fallback: treat as reserve
        let reserve = match arr.directive {
            "db" => "rb",
            "dw" => "rw",
            "dd" => "rd",
            "dq" => "rq",
            _ => "rb",
        };
        format!("{} {} {}", name, reserve, arr.count)
    }
}
