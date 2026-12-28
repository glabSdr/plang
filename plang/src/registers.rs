//! Register conventions of plang.
//!
//! Maps plang register names (`ret0`, `r0`, `l0`, ...) to x86-64 registers, defines
//! which registers carry arguments, locals and saved values, and renames registers
//! and named arguments inside a line.

use crate::text::{is_word_boundary, is_word_boundary_bytes};

/// Register name mappings (longest-first to avoid prefix collisions).
pub const REGISTER_MAP: &[(&str, &str)] = &[
    ("ret0", "rax"),
    ("ret1", "rdx"),
    ("r0",   "rdi"),
    ("r1",   "rsi"),
    ("l0",   "r11"),
    ("l1",   "r8"),
    ("l2",   "r9"),
    ("l3",   "r10"),
];

/// Syscall argument registers in order: rdi, rsi, rdx, r10, r8, r9.
/// Expressed as custom register names so they go through the normal pipeline.
pub const SYSCALL_ARG_REGS: &[&str] = &["r0", "r1", "ret1", "l3", "l1", "l2"];

/// Function argument registers — same convention as syscall args.
/// fn foo(a, b, c, d, e, f) → a=r0(rdi), b=r1(rsi), c=ret1(rdx),
///                              d=l3(r10), e=l1(r8), f=l2(r9)
pub const FN_ARG_REGS: &[&str] = &["r0", "r1", "ret1", "l3", "l1", "l2"];

/// Local variable registers in allocation order.
/// l1, l2, l3 first; l0 last (may conflict with syscall scratch).
pub const LOCAL_VAR_REGS: &[&str] = &["l1", "l2", "l3", "l0"];

/// Callee-saved registers used to preserve function arguments across syscalls.
/// These survive both `call` and `syscall` instructions.
pub const CALLEE_SAVED_REGS: &[&str] = &["rbx", "rbp", "r12", "r13", "r14", "r15"];

/// Check if `word` is one of our custom register names (before renaming).
pub fn is_custom_register(word: &str) -> bool {
    REGISTER_MAP.iter().any(|&(from, _)| from == word)
}

/// Replace all whole-word occurrences of custom register names in a string.
pub fn rename_registers(line: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut i = 0;
    let bytes = line.as_bytes();

    while i < bytes.len() {
        // Skip non-ASCII bytes (UTF-8 multi-byte chars can't be register names).
        if bytes[i] > 127 {
            // Find the full UTF-8 character and copy it.
            let ch_len = if bytes[i] & 0xE0 == 0xC0 { 2 }
            else if bytes[i] & 0xF0 == 0xE0 { 3 }
            else if bytes[i] & 0xF8 == 0xF0 { 4 }
            else { 1 };
            let end = (i + ch_len).min(bytes.len());
            result.push_str(&line[i..end]);
            i = end;
            continue;
        }

        let mut matched = false;

        for &(from, to) in REGISTER_MAP {
            let from_bytes = from.as_bytes();
            let end = i + from_bytes.len();
            if end <= bytes.len()
                && &bytes[i..end] == from_bytes
                && is_word_boundary_bytes(bytes, i, end)
            {
                result.push_str(to);
                i = end;
                matched = true;
                break;
            }
        }

        if !matched {
            result.push(bytes[i] as char);
            i += 1;
        }
    }

    result
}

/// Replace argument names with their mapped register names (whole-word).
/// Uses the same word-boundary logic as `rename_registers`.
pub fn rename_args(line: &str, arg_map: &[(String, String)]) -> String {
    if arg_map.is_empty() {
        return line.to_string();
    }
    let mut result = String::with_capacity(line.len());
    let mut i = 0;
    let bytes = line.as_bytes();

    while i < bytes.len() {
        let mut matched = false;
        for (from, to) in arg_map {
            let from_bytes = from.as_bytes();
            if i + from_bytes.len() <= bytes.len()
                && &bytes[i..i + from_bytes.len()] == from_bytes
                && is_word_boundary(line, i, i + from_bytes.len())
            {
                result.push_str(to);
                i += from_bytes.len();
                matched = true;
                break;
            }
        }
        if !matched {
            result.push(bytes[i] as char);
            i += 1;
        }
    }
    result
}
