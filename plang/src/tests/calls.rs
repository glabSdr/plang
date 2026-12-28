//! Tests: function calls.

use super::*;

#[test]
fn call_basic() {
    assert_eq!(process_line("print_hello()"), "call print_hello");
}

#[test]
fn call_with_indent() {
    assert_eq!(process_line("    print_hello()"), "    call print_hello");
}

#[test]
fn call_with_comment() {
    assert_eq!(
        process_line("print_hello() // call it"),
        "call print_hello ; call it"
    );
}

#[test]
fn call_not_syscall() {
    // `syscall` should NOT become `call syscall`.
    assert_eq!(process_line("syscall"), "syscall");
}

#[test]
fn call_not_fn_decl() {
    // `fn name () {` is a declaration, not a call.
    assert_eq!(process_line("fn foo () {"), "foo:");
}

#[test]
fn no_registers_line() {
    let line = "nop";
    assert_eq!(process_line(line), line);
}
