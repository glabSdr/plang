//! Tests: `os.*` system calls.

use super::*;

#[test]
fn os_exit() {
    assert_eq!(
        process_line("    os.exit(0)"),
        "    mov rax, 60\n    mov rdi, 0\n    syscall"
    );
}

#[test]
fn os_write() {
    assert_eq!(
        process_line("    os.write(1, msg, msg_len)"),
        "    mov rax, 1\n    mov rdi, 1\n    mov rsi, msg\n    mov rdx, msg_len\n    syscall"
    );
}

#[test]
fn os_read() {
    assert_eq!(
        process_line("    os.read(0, buf, 1024)"),
        "    mov rax, 0\n    mov rdi, 0\n    mov rsi, buf\n    mov rdx, 1024\n    syscall"
    );
}

#[test]
fn os_exit_with_comment() {
    assert_eq!(
        process_line("    os.exit(0) // done"),
        "    mov rax, 60\n    mov rdi, 0\n    syscall ; done"
    );
}

#[test]
fn os_unknown_not_matched() {
    // Unknown syscall name passes through as-is.
    assert_eq!(process_line("os.foobar(1)"), "os.foobar(1)");
}

#[test]
fn process_file_with_os_calls() {
    let input = "\
use 'format.inc'

msg str 'Hello, World!'
msg_len = $ - msg

fn main () {
    os.write(1, msg, msg_len)
    os.exit(0)
}
";
    let output = process_file(input);
    // write syscall
    assert!(output.contains("mov rax, 1\n"));
    assert!(output.contains("mov rdi, 1\n"));
    assert!(output.contains("mov rsi, msg\n"));
    assert!(output.contains("mov rdx, msg_len\n"));
    // exit syscall
    assert!(output.contains("mov rax, 60\n"));
    assert!(output.contains("mov rdi, 0\n"));
    // Two `syscall` instructions.
    assert_eq!(output.matches("syscall").count(), 2);
}

#[test]
fn process_file_address_of_in_call() {
    let input = "\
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
    // `&msg` in call → `r0 = &msg` → `mov rdi, msg` (& stripped)
    // but r0 is first arg (fd=1), r1 is second (&msg)
    assert!(output.contains("mov rdi, 1\n"));
    assert!(output.contains("mov rsi, msg\n"));  // & stripped
    assert!(output.contains("mov rdx, msg_len\n"));
    assert!(output.contains("call print\n"));
}
