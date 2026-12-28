//! Arithmetic expressions.
//!
//! Translates `dest = a OP b` with a single operator into instructions.

use crate::text::{find_outside_brackets, find_str_outside_brackets};

/// Inline arithmetic expression transform.
/// Converts `dest = a + b` → `mov dest, a` / `add dest, b`.
/// Supports +, -, *, /, %, &, |, ^, <<, >>.
/// Only handles simple `val OP val` — not nested expressions.
pub fn transform_inline_expr(indent: &str, dest: &str, expr: &str) -> Option<String> {
    // Two-char operators first.
    let ops: &[(&str, &str)] = &[
        ("<<", "shl"), (">>", "shr"),
    ];
    for &(op, instr) in ops {
        if let Some(pos) = find_str_outside_brackets(expr, op) {
            let lhs = expr[..pos].trim();
            let rhs = expr[pos + op.len()..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some(format!(
                    "{}mov {}, {}\n{}{} {}, {}",
                    indent, dest, lhs, indent, instr, dest, rhs
                ));
            }
        }
    }

    // Single-char operators.
    let single_ops: &[(char, &str)] = &[
        ('+', "add"), ('-', "sub"), ('*', "imul"),
        ('&', "and"), ('|', "or"),  ('^', "xor"),
    ];
    for &(op_char, instr) in single_ops {
        if let Some(pos) = find_outside_brackets(expr, op_char) {
            if pos == 0 { continue; }
            // Check it's not part of a two-char operator.
            let prev = expr.as_bytes()[pos - 1];
            if prev == b'=' || prev == b'!' || prev == b'<' || prev == b'>'
                || prev == b'-' || prev == b'+' || prev == b'*'
                || prev == b'/' || prev == b'&' || prev == b'|' {
                continue;
            }
            let lhs = expr[..pos].trim();
            let rhs = expr[pos + 1..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some(format!(
                    "{}mov {}, {}\n{}{} {}, {}",
                    indent, dest, lhs, indent, instr, dest, rhs
                ));
            }
        }
    }

    // Division: `/` → uses idiv (rax / operand, result in rax, remainder in rdx).
    if let Some(pos) = find_outside_brackets(expr, '/') {
        if pos > 0 && expr.as_bytes()[pos - 1] != b'/' {
            let lhs = expr[..pos].trim();
            let rhs = expr[pos + 1..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some(format!(
                    "{}mov rax, {}\n{}xor rdx, rdx\n{}mov rcx, {}\n{}idiv rcx\n{}mov {}, rax",
                    indent, lhs, indent, indent, rhs, indent, indent, dest
                ));
            }
        }
    }

    // Modulo: `%` → uses idiv, result in rdx.
    if let Some(pos) = expr.find('%') {
        let lhs = expr[..pos].trim();
        let rhs = expr[pos + 1..].trim();
        if !lhs.is_empty() && !rhs.is_empty() {
            return Some(format!(
                "{}mov rax, {}\n{}xor rdx, rdx\n{}mov rcx, {}\n{}idiv rcx\n{}mov {}, rdx",
                indent, lhs, indent, indent, rhs, indent, indent, dest
            ));
        }
    }

    None
}

/// Returns true for a `mov X, X` line, which has no effect and can be skipped.
pub fn is_noop_mov(line: &str) -> bool {
    line.trim()
        .strip_prefix("mov ")
        .and_then(|operands| operands.split_once(','))
        .is_some_and(|(dest, src)| dest.trim() == src.trim())
}
