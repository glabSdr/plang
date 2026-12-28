//! Assignments.
//!
//! Translates `dest = src` to `mov`, compound assignments (`+=`, `-=`, ...) to a
//! single instruction and `++`/`--` to `inc`/`dec`. Also orders groups of register
//! moves so that no value is overwritten before it is read.

use crate::registers::is_custom_register;
use crate::text::find_keyword;

/// Transform `var++` → `inc var` and `var--` → `dec var`.
pub fn transform_increment(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    if let Some(var) = trimmed.strip_suffix("++") {
        let var = var.trim();
        if !var.is_empty() && !var.contains(' ') {
            return Some(format!("{}inc {}", indent, var));
        }
    }
    if let Some(var) = trimmed.strip_suffix("--") {
        let var = var.trim();
        if !var.is_empty() && !var.contains(' ') {
            return Some(format!("{}dec {}", indent, var));
        }
    }
    None
}

/// Transform compound assignments: `a += b` → `add a, b`, `a -= b` → `sub a, b`, etc.
/// Also handles memory operands: `[rbx] += val`.
pub fn transform_compound_assignment(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let ops: &[(&str, &str)] = &[
        ("+=", "add"), ("-=", "sub"), ("*=", "imul"),
        ("&=", "and"), ("|=", "or"),  ("^=", "xor"),
    ];

    for &(op, instr) in ops {
        if let Some(pos) = trimmed.find(op) {
            // Make sure it's not `==`, `!=`, `<=`, `>=`
            if pos == 0 { continue; }
            let dest = trimmed[..pos].trim();
            let src = trimmed[pos + op.len()..].trim();
            if dest.is_empty() || src.is_empty() { continue; }

            // Memory operand [rbx] += val
            if dest.starts_with('[') && dest.ends_with(']') {
                let needs_size = src.parse::<i64>().is_ok();
                if needs_size {
                    return Some(format!("{}{} qword {}, {}", indent, instr, dest, src));
                }
                return Some(format!("{}{} {}, {}", indent, instr, dest, src));
            }

            return Some(format!("{}{} {}, {}", indent, instr, dest, src));
        }
    }
    None
}

/// Transform assignment syntax:  `dest = source`  →  `mov dest, source`
///
/// Only triggers when:
/// - There is exactly one `=` (not `==`)
/// - The left-hand side (after trimming) is a memory operand or a known
///   custom register name
///
/// If the LHS is anything else, the line is left as-is — it's likely
/// a fasm constant definition (`msg_len = $ - msg`).
pub fn transform_assignment(code: &str) -> String {
    // Don't touch `==` comparisons.
    if code.contains("==") {
        return code.to_string();
    }

    // Handle compound assignments first: +=, -=, *=, etc.
    if let Some(result) = transform_compound_assignment(code) {
        return result;
    }

    if let Some(eq_pos) = code.find('=') {
        let lhs_raw = &code[..eq_pos];
        let rhs_raw = &code[eq_pos + 1..];

        let lhs = lhs_raw.trim_end();
        let rhs = rhs_raw.trim_start();

        if lhs.is_empty() || rhs.is_empty() {
            return code.to_string();
        }

        let indent_len = lhs_raw.len() - lhs_raw.trim_start().len();
        let indent = &lhs_raw[..indent_len];
        let dest = lhs.trim_start();

        // Memory operand destination: `[rbx] = val`, `[rbx + 8] = val`,
        // `byte [rbx + N] = val`, `qword [rbx + N] = val`
        let is_mem_dest = dest.starts_with('[') && dest.ends_with(']')
            || dest.starts_with("byte [") || dest.starts_with("word [")
            || dest.starts_with("dword [") || dest.starts_with("qword [");
        if is_mem_dest {
            let rhs_val = rhs.trim_end();
            let rhs_clean = if rhs_val.starts_with('&') {
                format!("{}", &rhs_val[1..])
            } else {
                rhs_val.to_string()
            };

            // Check if RHS is also a memory operand → need temp register.
            let rhs_is_mem = rhs_clean.contains('[') && rhs_clean.contains(']');
            if rhs_is_mem {
                // Memory-to-memory: use r11 as temp.
                // Determine the size prefix for the temp load.
                let size_prefix = if rhs_clean.starts_with("byte ") { "byte " }
                else if rhs_clean.starts_with("word ") { "word " }
                else if rhs_clean.starts_with("dword ") { "dword " }
                else { "" };
                let rhs_mem = if size_prefix.is_empty() { &rhs_clean } else { rhs_clean[size_prefix.len()..].trim() };

                // For byte operations, use al (8-bit) for temp.
                // We use rax/al since r11 may be in use as a local variable.
                if size_prefix == "byte " || dest.starts_with("byte ") {
                    return format!(
                        "{}movzx rax, {}\n{}mov {}, al",
                        indent, rhs_clean, indent, dest
                    );
                }
                return format!(
                    "{}mov rax, {}\n{}mov {}, rax",
                    indent, rhs_mem, indent, dest
                );
            }

            // Use qword size hint for memory destinations with immediate values
            // to avoid ambiguous operand size in fasm.
            let needs_size = rhs_clean.parse::<i64>().is_ok();
            if needs_size && !dest.starts_with("byte ") && !dest.starts_with("word ")
                && !dest.starts_with("dword ") && !dest.starts_with("qword ") {
                return format!("{}mov qword {}, {}", indent, dest, rhs_clean);
            }
            return format!("{}mov {}, {}", indent, dest, rhs_clean);
        }

        // Only transform if dest is a known custom register.
        if !is_custom_register(dest) {
            return code.to_string();
        }

        // Skip no-op `mov reg, reg` (e.g. when fn arg is already in the right register).
        if dest == rhs.trim_end() {
            return String::new();
        }

        // `&name` — address-of: in fasm labels are already addresses,
        // so just strip the `&`.
        let rhs_val = rhs.trim_end();
        let rhs_clean = if rhs_val.starts_with('&') {
            format!("{}{}", &rhs_val[1..], &rhs[rhs_val.len()..])
        } else {
            rhs.to_string()
        };

        format!("{}mov {}, {}", indent, dest, rhs_clean)
    } else {
        code.to_string()
    }
}

/// Reorder assignment pairs to avoid register clobbering.
/// If assignment i writes to register R, and a later assignment j reads R
/// in its value, move j before i so it reads the old value.
pub fn reorder_assignments(assignments: &mut Vec<(String, String)>) {
    let n = assignments.len();
    if n <= 1 {
        return;
    }

    let mut changed = true;
    let mut safety = 0;
    while changed && safety < n * n {
        changed = false;
        safety += 1;
        for i in 0..assignments.len() - 1 {
            let dest_i = assignments[i].0.clone();
            for j in (i + 1)..assignments.len() {
                if find_keyword(&assignments[j].1, &dest_i).is_some() {
                    // j reads dest_i, but i writes to dest_i first → move j before i.
                    let moved = assignments.remove(j);
                    assignments.insert(i, moved);
                    changed = true;
                    break;
                }
            }
            if changed {
                break;
            }
        }
    }
}
