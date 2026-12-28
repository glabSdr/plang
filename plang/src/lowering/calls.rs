//! Calls and returns.
//!
//! Translates `name(args)`, `os.name(args)`, `return a, b` and `panic("text")` into
//! argument moves followed by `call`, `syscall` or `ret`.

use crate::lowering::assignment::reorder_assignments;
use crate::lowering::syscalls::SYSCALL_MAP;
use crate::registers::{FN_ARG_REGS, SYSCALL_ARG_REGS};
use crate::text::is_ident;

/// Transform `os.name(args)` → syscall setup + `syscall`.
/// Returns `Some(expanded)` if matched, `None` otherwise.
pub fn transform_syscall(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let rest = trimmed.strip_prefix("os.")?;

    // Find `(`.
    let paren_pos = rest.find('(')?;
    let name = &rest[..paren_pos];
    let close_pos = rest.rfind(')')?;

    // Look up syscall number.
    let syscall_num = SYSCALL_MAP.iter()
        .find(|(n, _)| *n == name)
        .map(|(_, num)| *num)?;

    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let args_str = rest[paren_pos + 1..close_pos].trim();

    let mut lines = Vec::new();

    // ret0 = syscall_number
    lines.push(format!("{}ret0 = {}", indent, syscall_num));

    // Map arguments to registers, then reorder to avoid clobbering.
    if !args_str.is_empty() {
        let mut arg_assignments: Vec<(String, String)> = Vec::new();
        for (i, val) in args_str.split(',').enumerate() {
            if i >= SYSCALL_ARG_REGS.len() {
                break;
            }
            let val = val.trim();
            if !val.is_empty() {
                arg_assignments.push((SYSCALL_ARG_REGS[i].to_string(), val.to_string()));
            }
        }

        reorder_assignments(&mut arg_assignments);

        for (reg, val) in &arg_assignments {
            lines.push(format!("{}{} = {}", indent, reg, val));
        }
    }

    lines.push(format!("{}syscall", indent));
    Some(lines.join("\n"))
}

/// Transform `name(args)` → `mov rdi, arg1\nmov rsi, arg2\ncall name`.
/// Also handles `name()` (no args) → `call name`, preserving indentation.
pub fn transform_call(code: &str) -> String {
    let trimmed = code.trim();

    // Find `(` — the name is everything before it (trimmed).
    if let Some(paren_pos) = trimmed.find('(') {
        let before = trimmed[..paren_pos].trim();

        // Name must be a single identifier, not `syscall`.
        if before.is_empty()
            || before.contains(' ')
            || !before.chars().all(|c| is_ident(c))
            || before == "syscall"
        {
            return code.to_string();
        }

        // Find matching `)`.
        let close_paren = trimmed.rfind(')');
        if close_paren.is_none() {
            return code.to_string();
        }
        let close_pos = close_paren.unwrap();

        // Everything after `)` should be whitespace only (trailing).
        let after_close = trimmed[close_pos + 1..].trim();
        if !after_close.is_empty() {
            return code.to_string();
        }

        let indent_len = code.len() - code.trim_start().len();
        let indent = &code[..indent_len];

        // Preserve trailing whitespace (before comment separator).
        let abs_close = code.rfind(')').unwrap() + 1;
        let trailing = &code[abs_close..];

        // Extract args between parens.
        let args_str = &trimmed[paren_pos + 1..close_pos].trim();
        if args_str.is_empty() {
            // `name()` → `call name`
            return format!("{}call {}{}", indent, before, trailing);
        }

        // `name(val1, val2)` → mov r0, val1 \n mov r1, val2 \n call name
        let mut arg_assignments: Vec<(String, String)> = Vec::new();
        for (i, val) in args_str.split(',').enumerate() {
            if i >= FN_ARG_REGS.len() {
                break;
            }
            let val = val.trim();
            if !val.is_empty() {
                arg_assignments.push((FN_ARG_REGS[i].to_string(), val.to_string()));
            }
        }

        reorder_assignments(&mut arg_assignments);

        let mut lines = Vec::new();
        for (reg, val) in &arg_assignments {
            lines.push(format!("{}{} = {}", indent, reg, val));
        }
        lines.push(format!("{}call {}{}", indent, before, trailing));
        return lines.join("\n");
    }

    code.to_string()
}

/// Transform `return val1, val2` → `mov rax, val1\nmov rdx, val2\nret`.
/// Also handles `return val1` (single return value) and bare `return`.
pub fn transform_return(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let rest = trimmed.strip_prefix("return")?;

    // `return` must be a whole word — not `return_value`.
    if let Some(c) = rest.chars().next() {
        if is_ident(c) {
            return None;
        }
    }

    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let rest = rest.trim();
    if rest.is_empty() {
        // bare `return` → `ret`
        return Some(format!("{}ret", indent));
    }

    let ret_regs = ["ret0", "ret1"];
    let mut lines = Vec::new();

    for (i, val) in rest.split(',').enumerate() {
        if i >= ret_regs.len() {
            break;
        }
        let val = val.trim();
        if !val.is_empty() {
            lines.push(format!("    {}{} = {}", indent, ret_regs[i], val));
        }
    }
    lines.push(format!("{}ret", indent));

    Some(lines.join("\n"))
}

/// Transform `panic("message")` → emit string, write to stderr, exit(1).
/// Returns (asm_code_lines, data_line_for_string) if matched.
pub fn transform_panic(code: &str, anon_counter: &mut usize) -> Option<(Vec<String>, String)> {
    let trimmed = code.trim();
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let rest = trimmed.strip_prefix("panic(")?;
    let rest = rest.strip_suffix(')')?;
    let msg = rest.trim();

    // Extract string content.
    if (msg.starts_with('"') && msg.ends_with('"')) || (msg.starts_with('\'') && msg.ends_with('\'')) {
        let inner = &msg[1..msg.len()-1];
        let label = format!("__panic_str_{}", *anon_counter);
        *anon_counter += 1;

        let data_line = format!("{} db '{}', 10", label, inner);

        let len = inner.len() + 1; // +1 for newline
        let mut code_lines = Vec::new();
        // write(2, msg, len) — stderr
        code_lines.push(format!("{}mov rax, 1", indent));      // sys_write
        code_lines.push(format!("{}mov rdi, 2", indent));       // stderr
        code_lines.push(format!("{}mov rsi, {}", indent, label));
        code_lines.push(format!("{}mov rdx, {}", indent, len));
        code_lines.push(format!("{}syscall", indent));
        // exit(1)
        code_lines.push(format!("{}mov rax, 60", indent));     // sys_exit
        code_lines.push(format!("{}mov rdi, 1", indent));       // exit code 1
        code_lines.push(format!("{}syscall", indent));

        return Some((code_lines, data_line));
    }

    None
}
