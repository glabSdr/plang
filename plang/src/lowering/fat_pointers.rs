//! Function signatures for passing `&str` as a pointer and a length.
//!
//! This support is unfinished: signatures are collected, but calls are not expanded
//! yet, so most of this module is currently unused.

#![allow(dead_code)]

use std::collections::HashMap;

use crate::text::is_ident;

/// Describes a function's parameter layout for fat-pointer &str support.
/// For each &str param, TWO register slots are consumed (ptr + len).
#[derive(Debug, Clone)]
pub struct FnSignature {
    /// Original param names in order.
    pub params: Vec<(String, String)>, // (name, type)
    /// True if any param is &str.
    pub has_str_params: bool,
}

/// Prescan source for function declarations and collect their signatures.
/// Also detects if a function uses `.len()` on its `&str` params.
pub fn prescan_fn_signatures(source: &str) -> HashMap<String, FnSignature> {
    let mut sigs = HashMap::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some(rest) = trimmed.strip_prefix("fn ") {
            let rest = rest.trim_start();
            if let Some(name_end) = rest.find(|c: char| c == '(' || c.is_whitespace()) {
                let name = &rest[..name_end];
                let after_name = rest[name_end..].trim();
                if !name.is_empty()
                    && after_name.starts_with('(')
                    && after_name.contains(')')
                {
                    let paren_open = after_name.find('(').unwrap();
                    let paren_close = after_name.find(')').unwrap();
                    let args_str = after_name[paren_open + 1..paren_close].trim().to_string();
                    let mut params = Vec::new();
                    let mut has_str_params = false;
                    let mut str_param_names: Vec<String> = Vec::new();
                    if !args_str.is_empty() {
                        for arg in args_str.split(',') {
                            let arg = arg.trim();
                            let (arg_name, arg_type) = if let Some(colon) = arg.find(':') {
                                (arg[..colon].trim().to_string(), arg[colon + 1..].trim().to_string())
                            } else {
                                (arg.to_string(), String::new())
                            };
                            if arg_type == "&str" {
                                has_str_params = true;
                                str_param_names.push(arg_name.clone());
                            }
                            params.push((arg_name, arg_type));
                        }
                    }

                    // Scan function body for `.len()` usage on &str params.
                    let mut uses_len_on_str = false;
                    if has_str_params {
                        let mut j = i + 1;
                        let mut brace_depth = 1i32;
                        while j < lines.len() && brace_depth > 0 {
                            let bt = lines[j].trim();
                            for ch in bt.chars() {
                                match ch {
                                    '{' => brace_depth += 1,
                                    '}' => brace_depth -= 1,
                                    _ => {}
                                }
                            }
                            // Check for `param_name.len()`.
                            for pname in &str_param_names {
                                if bt.contains(&format!("{}.len()", pname)) {
                                    uses_len_on_str = true;
                                }
                            }
                            j += 1;
                        }
                    }

                    sigs.insert(name.to_string(), FnSignature {
                        params,
                        has_str_params: has_str_params && uses_len_on_str,
                    });
                }
            }
        }
        i += 1;
    }
    sigs
}

/// For a function with &str params, compute the register mapping.
/// Each &str param consumes 2 slots (ptr + len); other params consume 1.
/// Returns: Vec<(param_name, register, Option<len_register>)>
pub fn compute_fat_ptr_arg_map(sig: &FnSignature) -> Vec<(String, String, Option<String>)> {
    static FN_REGS: &[&str] = &["rdi", "rsi", "rdx", "r10", "r8", "r9"];
    let mut result = Vec::new();
    let mut reg_idx = 0;
    for (name, ty) in &sig.params {
        if reg_idx >= FN_REGS.len() { break; }
        if ty == "&str" {
            let ptr_reg = FN_REGS[reg_idx].to_string();
            reg_idx += 1;
            let len_reg = if reg_idx < FN_REGS.len() {
                let r = FN_REGS[reg_idx].to_string();
                reg_idx += 1;
                Some(r)
            } else {
                None
            };
            result.push((name.clone(), ptr_reg, len_reg));
        } else {
            result.push((name.clone(), FN_REGS[reg_idx].to_string(), None));
            reg_idx += 1;
        }
    }
    result
}

/// Expand call sites for functions with &str params (fat pointers).
/// `print(msg)` → `print(msg, __msg_len)` if `print` takes `&str`.
/// `print(new_line)` → `print(new_line, __new_line_len)` etc.
pub fn expand_fat_ptr_calls(
    line: &str,
    fn_signatures: &HashMap<String, FnSignature>,
    data_lines: &[String],
) -> String {
    let trimmed = line.trim();

    // Quick check: does this look like a function call?
    let paren_pos = match trimmed.find('(') {
        Some(p) => p,
        None => return line.to_string(),
    };
    let before = trimmed[..paren_pos].trim();
    if before.is_empty() || before.contains(' ') || !before.chars().all(|c| is_ident(c)) {
        return line.to_string();
    }

    // Check if the function has &str params.
    let sig = match fn_signatures.get(before) {
        Some(s) if s.has_str_params => s,
        _ => return line.to_string(),
    };

    // Find matching close paren.
    let close_pos = match trimmed.rfind(')') {
        Some(p) => p,
        None => return line.to_string(),
    };

    // Parse the arguments.
    let args_str = trimmed[paren_pos + 1..close_pos].trim();
    let args: Vec<&str> = if args_str.is_empty() {
        Vec::new()
    } else {
        args_str.split(',').map(|a| a.trim()).collect()
    };

    // Only expand if the number of caller args matches the original param count.
    // If the caller already passes more args (manual length passing), don't expand.
    if args.len() != sig.params.len() {
        return line.to_string();
    }

    // Build expanded args: for each &str param, insert a hidden length arg after it.
    let mut new_args: Vec<String> = Vec::new();
    let mut arg_idx = 0;
    for (_, param_ty) in &sig.params {
        if arg_idx >= args.len() { break; }
        let arg_val = args[arg_idx];
        new_args.push(arg_val.to_string());
        arg_idx += 1;

        if param_ty == "&str" {
            // Insert hidden length arg.
            // Check if arg is an address-of expression: `&name` → len = `__name_len`
            let base_name = if let Some(stripped) = arg_val.strip_prefix('&') {
                stripped.trim().to_string()
            } else {
                arg_val.to_string()
            };

            // The length constant is `__base_len` or we look for `base_len = $ - base`.
            let len_const = format!("__{}_len", base_name);

            // Check if a matching `= $ - base_name` exists in data_lines.
            let has_data_len = data_lines.iter().any(|dl| {
                let dt = dl.trim();
                // Pattern: `name = $ - base_name` or `__base_len = $ - base_name`
                dt.contains(&format!("= $ - {}", base_name))
            });

            if has_data_len {
                // Find the actual constant name from data_lines.
                let mut found_name = len_const.clone();
                for dl in data_lines {
                    let dt = dl.trim();
                    if dt.ends_with(&format!("= $ - {}", base_name)) || dt.contains(&format!("= $ - {}", base_name)) {
                        if let Some(eq_pos) = dt.find('=') {
                            found_name = dt[..eq_pos].trim().to_string();
                            break;
                        }
                    }
                }
                new_args.push(found_name);
            } else {
                // Generate automatic length constant name.
                // It doesn't exist yet — we'll auto-generate it after all data lines.
                new_args.push(len_const);
            }
        }
    }

    let indent_len = line.len() - line.trim_start().len();
    let indent = &line[..indent_len];
    let after_close = &trimmed[close_pos + 1..];

    format!("{}{}({}){}", indent, before, new_args.join(", "), after_close)
}
