//! Method call syntax.
//!
//! Recognizes `object.method(args)` and rewrites it as a plain call of the
//! generated function: `Name_method(&object, args)`.

use std::collections::HashMap;

use crate::text::is_ident;

/// Try to transform a method call: `var.method(args)` → `StructName_method(&var, args)`
/// Returns Some(transformed_line) if this is a method call, None otherwise.
/// Handles standalone calls like `x.set_v(42)` and `x.get_v()`.
pub fn transform_method_call(
    code: &str,
    var_types: &HashMap<String, String>,
    method_map: &HashMap<(String, String), String>,
) -> Option<String> {
    let trimmed = code.trim();

    // Find `word.word(` pattern.
    let dot_pos = trimmed.find('.')?;
    let var_name = trimmed[..dot_pos].trim();
    if var_name.is_empty() || !var_name.chars().all(|c| is_ident(c)) {
        return None;
    }

    let after_dot = &trimmed[dot_pos + 1..];
    let paren_pos = after_dot.find('(')?;
    let method_name = after_dot[..paren_pos].trim();
    if method_name.is_empty() || !method_name.chars().all(|c| is_ident(c)) {
        return None;
    }

    // Skip .len() — that's a built-in.
    if method_name == "len" {
        return None;
    }

    // Look up the variable's struct type.
    let struct_type = var_types.get(var_name)?;

    // Look up the mangled function name.
    let key = (struct_type.clone(), method_name.to_string());
    let mangled_name = method_map.get(&key)?;

    // Extract the arguments from the parentheses.
    let close_paren = after_dot.rfind(')')?;
    let args_str = after_dot[paren_pos + 1..close_paren].trim();

    // Build the transformed call: `StructName_method(&var, args)`
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    if args_str.is_empty() {
        Some(format!("{}{}(&{})", indent, mangled_name, var_name))
    } else {
        Some(format!("{}{}(&{}, {})", indent, mangled_name, var_name, args_str))
    }
}

/// Extract a method call from the right side of an assignment: `x.get_v()`
/// Returns Some((var_name, method_name, args_str)) if found.
pub fn parse_method_call_expr(expr: &str) -> Option<(&str, &str, &str)> {
    let trimmed = expr.trim();
    let dot_pos = trimmed.find('.')?;
    let var_name = trimmed[..dot_pos].trim();
    if var_name.is_empty() || !var_name.chars().all(|c| is_ident(c)) {
        return None;
    }
    let after_dot = &trimmed[dot_pos + 1..];
    let paren_pos = after_dot.find('(')?;
    let method_name = after_dot[..paren_pos].trim();
    if method_name.is_empty() || !method_name.chars().all(|c| is_ident(c)) {
        return None;
    }
    if method_name == "len" { return None; }
    let close_paren = after_dot.rfind(')')?;
    let args_str = after_dot[paren_pos + 1..close_paren].trim();
    Some((var_name, method_name, args_str))
}
