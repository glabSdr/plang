//! Translation of single statements into fasm instructions.
//!
//! The functions here work on one line (or a part of it) and keep no state
//! between lines. State is handled by the `transpiler` module.

/// `=`, `+=`, `++` and the ordering of register moves.
pub mod assignment;
/// Function calls, `os.*` system calls, `return` and `panic`.
pub mod calls;
/// Line classification and the default translation pipeline.
pub mod classify;
/// Conditions, comparison jumps and ranges.
pub mod conditions;
/// `let` declarations and `.len()`.
pub mod declarations;
/// Arithmetic expressions with one operator.
pub mod expressions;
/// Unfinished support for passing `&str` as pointer and length.
pub mod fat_pointers;
/// Linux system call numbers.
pub mod syscalls;
