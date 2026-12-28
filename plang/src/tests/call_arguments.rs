//! Tests: calls with arguments.

use super::*;

#[test]
fn call_with_args() {
    assert_eq!(
        process_line("    a(5, 10)"),
        "    mov rdi, 5\n    mov rsi, 10\n    call a"
    );
}

#[test]
fn call_with_one_arg() {
    assert_eq!(
        process_line("    foo(42)"),
        "    mov rdi, 42\n    call foo"
    );
}

#[test]
fn call_with_register_arg() {
    assert_eq!(
        process_line("    foo(ret0)"),
        "    mov rdi, rax\n    call foo"
    );
}
