//! Tests: `return` statements.

use super::*;

#[test]
fn return_single_value() {
    assert_eq!(
        process_line("    return 4"),
        "        mov rax, 4\n    ret"
    );
}

#[test]
fn return_two_values() {
    assert_eq!(
        process_line("    return 4, 10"),
        "        mov rax, 4\n        mov rdx, 10\n    ret"
    );
}

#[test]
fn return_bare() {
    assert_eq!(process_line("    return"), "    ret");
}

#[test]
fn return_with_comment() {
    // Note: `ret0`/`ret1` in comment also get renamed to `rax`/`rdx`.
    assert_eq!(
        process_line("    return 4, 10 // ret0, ret1"),
        "        mov rax, 4\n        mov rdx, 10\n    ret ; rax, rdx"
    );
}

#[test]
fn return_not_partial() {
    // `return_code` should NOT match.
    assert_eq!(process_line("return_code"), "return_code");
}
