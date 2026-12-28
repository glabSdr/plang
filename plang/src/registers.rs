//! Register conventions of plang.
//!
//! Maps plang register names (`ret0`, `r0`, `l0`, ...) to x86-64 registers, defines
//! which registers carry arguments, locals and saved values, and renames registers
//! and named arguments inside a line.

use crate::text::{is_after_dot, replace_words};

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
/// Text in quotes stays unchanged.
pub fn rename_registers(line: &str) -> String {
    replace_words(line, |word, _| {
        REGISTER_MAP.iter().find(|(from, _)| *from == word).map(|(_, to)| *to)
    })
}

/// Replace argument names with their mapped register names (whole-word). A name after a
/// dot is a field or label and stays unchanged, as does text in quotes.
pub fn rename_args(line: &str, arg_map: &[(String, String)]) -> String {
    if arg_map.is_empty() {
        return line.to_string();
    }
    replace_words(line, |word, start| {
        if is_after_dot(line, start) {
            return None;
        }
        arg_map.iter().find(|(from, _)| from == word).map(|(_, to)| to.as_str())
    })
}
