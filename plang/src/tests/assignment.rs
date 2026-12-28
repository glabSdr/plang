//! Tests: assignments and `&` address-of.

use super::*;

#[test]
fn simple_assignment() {
    assert_eq!(process_line("r0 = r1"), "mov rdi, rsi");
    assert_eq!(process_line("ret0 = 42"), "mov rax, 42");
    assert_eq!(process_line("r0 = [rbp-8]"), "mov rdi, [rbp-8]");
}

#[test]
fn assignment_with_indent() {
    assert_eq!(process_line("    r0 = r1"), "    mov rdi, rsi");
    assert_eq!(process_line("\tret0 = 1"), "\tmov rax, 1");
}

#[test]
fn assignment_with_comment() {
    assert_eq!(
        process_line("    r0 = r1  // r0 gets r1"),
        "    mov rdi, rsi  ; rdi gets rsi"
    );
}

#[test]
fn no_assignment_plain_instruction() {
    // Lines without `=` pass through unchanged (except register rename).
    assert_eq!(process_line("add r0, r1"), "add rdi, rsi");
    assert_eq!(process_line("push r0"), "push rdi");
    assert_eq!(process_line("ret"), "ret");
}

#[test]
fn double_equals_not_transformed() {
    assert_eq!(process_line("cmp r0 == r1"), "cmp rdi == rsi");
}

#[test]
fn fasm_constant_not_transformed() {
    // `msg_len = $ - msg` is a fasm constant, not a mov.
    assert_eq!(process_line("msg_len = $ - msg"), "msg_len = $ - msg");
    assert_eq!(process_line("    SIZE = 4096"), "    SIZE = 4096");
}

#[test]
fn address_of_operator() {
    // `&msg` → strip `&`, fasm labels are already addresses.
    assert_eq!(process_line("r0 = &msg"), "mov rdi, msg");
    assert_eq!(process_line("    r1 = &buffer"), "    mov rsi, buffer");
}

#[test]
fn address_of_with_comment() {
    assert_eq!(
        process_line("r1 = &msg  // pointer"),
        "mov rsi, msg  ; pointer"
    );
}

#[test]
fn full_line_mixed() {
    assert_eq!(
        process_line("    ret0 = l1  // return value = local 1"),
        "    mov rax, r8  ; return value = local 1"
    );
}
