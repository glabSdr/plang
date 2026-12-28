//! Tests: function arguments in a whole file.

use super::*;

#[test]
fn process_file_fn_args() {
    let input = "\
fn add (x: i64, y: i64) {
    ret0 = x
    add ret0, y
    return ret0
}
";
    let output = process_file(input);
    // `x` → `rbx` (callee-saved), `y` → `rbp` (callee-saved)
    assert!(output.contains("push rbx"));        // save callee-saved regs
    assert!(output.contains("push rbp"));
    assert!(output.contains("mov rbx, rdi"));    // copy x from rdi to rbx
    assert!(output.contains("mov rbp, rsi"));    // copy y from rsi to rbp
    assert!(output.contains("mov rax, rbx"));    // ret0 = x → mov rax, rbx
    assert!(output.contains("add rax, rbp"));    // add ret0, y → add rax, rbp
    assert!(output.contains("pop rbp"));         // restore callee-saved
    assert!(output.contains("pop rbx"));
    assert!(output.contains("ret"));
}

#[test]
fn process_file_fn_args_and_call() {
    let input = "\
fn a (arg1: i64, arg2: i64) {
    return 4, 10
}

fn main () {
    a(5, 20)
    ret0 = 60
    r0 = 0
    syscall
}
";
    let output = process_file(input);
    // fn a declaration
    assert!(output.contains("a:\n"));
    // return 4, 10 → mov rax, 4 + mov rdx, 10 + ret
    assert!(output.contains("mov rax, 4"));
    assert!(output.contains("mov rdx, 10"));
    // call a(5, 20) → mov rdi, 5 + mov rsi, 20 + call a
    assert!(output.contains("mov rdi, 5"));
    assert!(output.contains("mov rsi, 20"));
    assert!(output.contains("call a"));
}
