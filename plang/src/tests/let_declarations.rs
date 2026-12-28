//! Tests: `let` declarations.

use super::*;

#[test]
fn parse_let_basic() {
    let r = parse_let_decl("let x: i64 = 42");
    assert_eq!(r, Some(("x".into(), "i64".into(), "42".into())));
}

#[test]
fn parse_let_str() {
    let r = parse_let_decl("let msg: str = \"Hello\"");
    assert_eq!(r, Some(("msg".into(), "str".into(), "\"Hello\"".into())));
}

#[test]
fn parse_let_pointer_type() {
    let r = parse_let_decl("let buf: &str = &data");
    assert_eq!(r, Some(("buf".into(), "&str".into(), "&data".into())));
}

#[test]
fn parse_let_not_let() {
    assert_eq!(parse_let_decl("msg str 'Hello'"), None);
    assert_eq!(parse_let_decl("r0 = 5"), None);
}

#[test]
fn double_quotes_to_single() {
    assert_eq!(double_to_single_quotes("\"Hello\""), "'Hello'");
    assert_eq!(double_to_single_quotes("42"), "42");
    assert_eq!(double_to_single_quotes("'already'"), "'already'");
}

#[test]
fn let_global_str() {
    let input = "\
let msg: str = \"Hello, World!\"
";
    let output = process_file(input);
    assert!(output.contains("msg db 'Hello, World!'\n"));
}

#[test]
fn let_global_i64() {
    let input = "\
let count: i64 = 10
";
    let output = process_file(input);
    assert!(output.contains("count dq 10\n"));
}

#[test]
fn let_global_u8() {
    let input = "\
let flag: u8 = 1
";
    let output = process_file(input);
    assert!(output.contains("flag db 1\n"));
}

#[test]
fn let_global_with_comment() {
    let input = "\
let msg: str = \"Hi\" // greeting
";
    let output = process_file(input);
    assert!(output.contains("msg db 'Hi' ; greeting\n"));
}

#[test]
fn let_fn_i64() {
    let input = "\
fn main () {
    let x: i64 = 42
    os.exit(0)
}
";
    let output = process_file(input);
    // x → l1 → r8
    assert!(output.contains("mov r8, 42\n"));
}

#[test]
fn let_fn_multiple_locals() {
    let input = "\
fn main () {
    let a: i64 = 1
    let b: i64 = 2
    let c: i64 = 3
    os.exit(0)
}
";
    let output = process_file(input);
    // a→l1→r8, b→l2→r9, c→l3→r10
    assert!(output.contains("mov r8, 1\n"));
    assert!(output.contains("mov r9, 2\n"));
    assert!(output.contains("mov r10, 3\n"));
}

#[test]
fn let_fn_use_local_after_decl() {
    let input = "\
fn main () {
    let x: i64 = 42
    ret0 = x
    os.exit(ret0)
}
";
    let output = process_file(input);
    // x → l1 → r8
    assert!(output.contains("mov r8, 42\n"));
    // ret0 = x → after renaming x→l1: ret0 = l1 → mov rax, r8
    assert!(output.contains("mov rax, r8\n"));
}

#[test]
fn let_fn_str_emits_global_buffer() {
    let input = "\
fn main () {
    let greeting: str = \"Hi there\"
    os.exit(0)
}
";
    let output = process_file(input);
    // String buffer in data segment
    assert!(output.contains("greeting db 'Hi there'\n"));
    // Pointer in register (l1→r8): mov r8, greeting
    assert!(output.contains("mov r8, greeting\n"));
}

#[test]
fn let_fn_local_with_arg() {
    // Local vars coexist with function args.
    let input = "\
fn calc (n: i64) {
    let result: i64 = 0
    add result, n
    return result
}
";
    let output = process_file(input);
    // n → rbx (callee-saved), result → l1 → r8 (local var)
    assert!(output.contains("push rbx\n"));
    assert!(output.contains("mov rbx, rdi\n"));
    assert!(output.contains("mov r8, 0\n"));
    // `add result, n` → `add r8, rbx`
    assert!(output.contains("add r8, rbx\n"));
    // return result → mov rax, r8 + pop rbx + ret
    assert!(output.contains("mov rax, r8\n"));
    assert!(output.contains("pop rbx\n"));
    assert!(output.contains("ret"));
}

#[test]
fn let_fn_fourth_local_uses_l0() {
    let input = "\
fn main () {
    let a: i64 = 1
    let b: i64 = 2
    let c: i64 = 3
    let d: i64 = 4
    os.exit(0)
}
";
    let output = process_file(input);
    // a→l1→r8, b→l2→r9, c→l3→r10, d→l0→r11
    assert!(output.contains("mov r8, 1\n"));
    assert!(output.contains("mov r9, 2\n"));
    assert!(output.contains("mov r10, 3\n"));
    assert!(output.contains("mov r11, 4\n"));
}

#[test]
fn let_fn_overflow_to_stack_placeholder() {
    let input = "\
fn main () {
    let a: i64 = 1
    let b: i64 = 2
    let c: i64 = 3
    let d: i64 = 4
    let e: i64 = 5
    os.exit(0)
}
";
    let output = process_file(input);
    // 5th local exceeds register pool → stack placeholder
    assert!(output.contains("; TODO: stack allocation for 'e'"));
}

#[test]
fn let_mixed_old_and_new_syntax() {
    // Old syntax (without `let`) and new `let` syntax coexist.
    let input = "\
msg str 'Direct'
let greeting: str = \"Via let\"
";
    let output = process_file(input);
    assert!(output.contains("msg db 'Direct'\n"));
    assert!(output.contains("greeting db 'Via let'\n"));
}

#[test]
fn let_global_fasm_constant_coexist() {
    // `let` and plain fasm constants coexist.
    let input = "\
let msg: str = \"Hello\"
msg_len = $ - msg
";
    let output = process_file(input);
    assert!(output.contains("msg db 'Hello'\n"));
    assert!(output.contains("msg_len = $ - msg\n"));
}

#[test]
fn process_file_hello_with_let() {
    let input = "\
use 'format.inc'

let msg: str = \"Hello, World!\"
let msg_len: u64 = msg.len()

fn main () {
    print(1, &msg, msg_len)
    os.exit(0)
}

fn print (fd: i64, buf: &str, len: i64) {
    os.write(fd, buf, len)
    return
}
";
    let output = process_file(input);
    assert!(output.starts_with("include 'format.inc'\n"));
    assert!(output.contains("msg db 'Hello, World!'\n"));
    assert!(output.contains("msg_len = $ - msg\n"));
    assert!(output.contains("mov rdi, 1\n"));
    assert!(output.contains("mov rsi, msg\n"));
    assert!(output.contains("mov rdx, msg_len\n"));
    assert!(output.contains("call print\n"));
}
