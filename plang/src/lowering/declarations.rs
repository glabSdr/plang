//! Parsing of `let` declarations.
//!
//! Splits `let name: type = value` into its parts and recognizes `name.len()`.
//! The code for a declaration is generated in `transpiler::let_declarations`.

use crate::text::is_ident;

/// Parse a `let name: type = value` or `let name: type` declaration.
/// Returns `Some((name, type_str, value))` on success.
/// When there is no `= value`, value is an empty string.
pub fn parse_let_decl(code: &str) -> Option<(String, String, String)> {
    let trimmed = code.trim();
    let rest = trimmed.strip_prefix("let ")?;
    let rest = rest.trim_start();

    // Try `name: type [= value]` first.
    if let Some(colon_pos) = rest.find(':') {
        let name = rest[..colon_pos].trim().to_string();
        if name.is_empty() {
            return None;
        }

        let after_colon = &rest[colon_pos + 1..];

        if let Some(eq_pos) = after_colon.find('=') {
            let var_type = after_colon[..eq_pos].trim().to_string();
            if var_type.is_empty() {
                return None;
            }
            let value = after_colon[eq_pos + 1..].trim().to_string();
            if value.is_empty() {
                return None;
            }
            return Some((name, var_type, value));
        } else {
            // No `=`, just `let name: type`
            let var_type = after_colon.trim().to_string();
            if var_type.is_empty() {
                return None;
            }
            return Some((name, var_type, String::new()));
        }
    }

    // Fallback: `let name = expr` (no type annotation → default u64).
    if let Some(eq_pos) = rest.find('=') {
        let name = rest[..eq_pos].trim().to_string();
        if name.is_empty() {
            return None;
        }
        let value = rest[eq_pos + 1..].trim().to_string();
        if value.is_empty() {
            return None;
        }
        return Some((name, "u64".to_string(), value));
    }

    None
}

/// Check if `value` is a `.len()` method call on an identifier.
/// `msg.len()` → `Some("msg")`.
pub fn parse_len_method(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    let rest = trimmed.strip_suffix(".len()")?;
    if !rest.is_empty() && rest.chars().all(|c| is_ident(c)) {
        Some(rest)
    } else {
        None
    }
}
