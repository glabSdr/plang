//! Conditions and ranges.
//!
//! Parses comparisons, `||`, `&&` and `a..b` ranges, and emits `cmp`/`test` followed
//! by the matching conditional jump.

/// Parse a comparison condition like `x == 5`, `r0 > 10`, `a != b`.
/// Returns (lhs, operator, rhs).
pub fn parse_condition(cond: &str) -> Option<(String, String, String)> {
    // Order matters: check two-char operators before single-char ones.
    let ops = ["==", "!=", ">=", "<=", ">", "<"];
    for op in &ops {
        if let Some(pos) = cond.find(op) {
            let lhs = cond[..pos].trim().to_string();
            let rhs = cond[pos + op.len()..].trim().to_string();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some((lhs, op.to_string(), rhs));
            }
        }
    }
    None
}

/// Check if a condition string contains `||` (logical OR).
/// Returns the two halves if so.
pub fn split_or_condition(cond: &str) -> Option<(String, String)> {
    if let Some(pos) = cond.find("||") {
        let left = cond[..pos].trim().to_string();
        let right = cond[pos + 2..].trim().to_string();
        if !left.is_empty() && !right.is_empty() {
            return Some((left, right));
        }
    }
    None
}

/// Check if a condition string contains `&&` (logical AND).
pub fn split_and_condition(cond: &str) -> Option<(String, String)> {
    if let Some(pos) = cond.find("&&") {
        let left = cond[..pos].trim().to_string();
        let right = cond[pos + 2..].trim().to_string();
        if !left.is_empty() && !right.is_empty() {
            return Some((left, right));
        }
    }
    None
}

/// Check if a comparison operand contains arithmetic (e.g. `self.length + size`).
/// Returns (left, op, right) of the arithmetic, or None if it's a simple value.
pub fn parse_arithmetic_operand(operand: &str) -> Option<(String, char, String)> {
    // Check for +, - in the operand (but not inside [] brackets and not at position 0).
    for &op_char in &['+', '-'] {
        let mut bracket_depth = 0i32;
        for (pos, ch) in operand.char_indices() {
            match ch {
                '[' => { bracket_depth += 1; }
                ']' => { bracket_depth -= 1; }
                _ => {}
            }
            if ch == op_char && pos > 0 && bracket_depth == 0 {
                // Make sure it's not part of `+=` or `-=`
                let next = operand.as_bytes().get(pos + 1);
                if next == Some(&b'=') { continue; }
                let prev = operand.as_bytes()[pos - 1];
                if prev == b'=' || prev == b'!' || prev == b'<' || prev == b'>' { continue; }
                let lhs = operand[..pos].trim().to_string();
                let rhs = operand[pos + 1..].trim().to_string();
                if !lhs.is_empty() && !rhs.is_empty() {
                    return Some((lhs, op_char, rhs));
                }
            }
        }
    }
    None
}

/// Emit code for a single comparison condition, handling arithmetic operands.
/// Returns the lines to push to code_lines (cmp + conditional jump).
pub fn emit_condition_code(
    cond_str: &str,
    indent: &str,
    jump_label: &str,
    invert: bool,
) -> Vec<String> {
    let mut lines = Vec::new();

    if let Some((lhs, op, rhs)) = parse_condition(cond_str) {
        let jmp_instr = if invert { jump_for_inverse(&op) } else { jump_for_direct(&op) };

        // Check if LHS has arithmetic.
        if let Some((a_lhs, a_op, a_rhs)) = parse_arithmetic_operand(&lhs) {
            // Need a temp register. Use r11 (caller-saved, not used for args).
            let arith_instr = match a_op {
                '+' => "add",
                '-' => "sub",
                _ => "add",
            };
            lines.push(format!("{}mov r11, {}", indent, a_lhs));
            lines.push(format!("{}{} r11, {}", indent, arith_instr, a_rhs));
            lines.push(format!("{}cmp r11, {}", indent, rhs));
        } else {
            lines.push(format!("{}cmp {}, {}", indent, lhs, rhs));
        }
        lines.push(format!("{}{} {}", indent, jmp_instr, jump_label));
    } else {
        // Single value: test + jz/jnz
        let val_r = cond_str.to_string();
        if invert {
            lines.push(format!("{}test {}, {}", indent, val_r, val_r));
            lines.push(format!("{}jz {}", indent, jump_label));
        } else {
            lines.push(format!("{}test {}, {}", indent, val_r, val_r));
            lines.push(format!("{}jnz {}", indent, jump_label));
        }
    }

    lines
}

/// Get the fasm jump instruction for the INVERSE of a comparison operator.
/// Used for if/else: jump to else when condition is FALSE.
pub fn jump_for_inverse(op: &str) -> &'static str {
    match op {
        "==" => "jne",
        "!=" => "je",
        "<"  => "jge",
        ">"  => "jle",
        "<=" => "jg",
        ">=" => "jl",
        _    => "jne",
    }
}

/// Get the fasm jump instruction for a comparison operator (direct match).
/// Used for match arms: jump to arm when condition is TRUE.
pub fn jump_for_direct(op: &str) -> &'static str {
    match op {
        "==" => "je",
        "!=" => "jne",
        "<"  => "jl",
        ">"  => "jg",
        "<=" => "jle",
        ">=" => "jge",
        _    => "je",
    }
}

/// Parse a range expression `a..b` for `for` loops.
/// Returns (start, end). Supports `a..=b` for inclusive range.
pub fn parse_range(expr: &str) -> Option<(String, String, bool)> {
    if let Some(pos) = expr.find("..=") {
        let start = expr[..pos].trim().to_string();
        let end = expr[pos + 3..].trim().to_string();
        if !start.is_empty() && !end.is_empty() {
            return Some((start, end, true)); // inclusive
        }
    } else if let Some(pos) = expr.find("..") {
        let start = expr[..pos].trim().to_string();
        let end = expr[pos + 2..].trim().to_string();
        if !start.is_empty() && !end.is_empty() {
            return Some((start, end, false)); // exclusive
        }
    }
    None
}
