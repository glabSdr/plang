//! Tests: the `.len()` method.

use super::*;

#[test]
fn parse_len_method_basic() {
    assert_eq!(parse_len_method("msg.len()"), Some("msg"));
    assert_eq!(parse_len_method("  buf.len()  "), Some("buf"));
    assert_eq!(parse_len_method("42"), None);
    assert_eq!(parse_len_method(".len()"), None);
}

#[test]
fn let_global_len() {
    let input = "\
let msg: str = \"Hello\"
let msg_len: u64 = msg.len()
";
    let output = process_file(input);
    assert!(output.contains("msg db 'Hello'\n"));
    assert!(output.contains("msg_len = $ - msg\n"));
}

#[test]
fn let_global_len_with_comment() {
    let input = "\
let data: str = \"abc\"
let data_len: u64 = data.len() // size
";
    let output = process_file(input);
    assert!(output.contains("data_len = $ - data ; size\n"));
}

#[test]
fn let_fn_len_emits_data_constant() {
    // `.len()` inside a function emits the constant in the data
    // segment and does NOT allocate a register.
    let input = "\
fn main () {
    let msg: str = \"Hi\"
    let msg_len: u64 = msg.len()
    os.write(1, &msg, msg_len)
    os.exit(0)
}
";
    let output = process_file(input);
    // Data segment: buffer + constant side by side.
    assert!(output.contains("msg db 'Hi'\n"));
    assert!(output.contains("msg_len = $ - msg\n"));
    // msg → l1 → r8 (pointer register).
    assert!(output.contains("mov r8, msg\n"));
    // os.write(1, &msg, msg_len):
    //   after rename: os.write(1, &l1, msg_len)
    //   → ret0=1, r0=1, r1=&l1→l1, ret1=msg_len
    //   → mov rax,1 / mov rdi,1 / mov rsi,r8 / mov rdx,msg_len / syscall
    assert!(output.contains("mov rdx, msg_len\n"));
    // msg_len must NOT become a register (r9, r8, etc.).
    assert!(!output.contains("$ - r8"));
    assert!(!output.contains("$ - r9"));
}

#[test]
fn let_fn_full_hello_world() {
    // The user's exact example.
    let input = "\
use 'format.inc'

fn main () {
    let msg: str = \"Hello, World!\"
    let msg_len: u64 = msg.len()

    print(1, &msg, msg_len)
    os.exit(0)
}

fn print (fd: i64, buf: &str, len: i64) {
    os.write(fd, buf, len)
    return
}
";
    let output = process_file(input);
    // Data segment
    assert!(output.contains("msg db 'Hello, World!'\n"));
    assert!(output.contains("msg_len = $ - msg\n"));
    // Code segment — no `$ - r8` nonsense
    assert!(!output.contains("$ - r8"));
    // print call: 1, pointer to msg (r8), msg_len (constant)
    assert!(output.contains("call print\n"));
    assert!(output.contains("mov rdx, msg_len\n"));
}
