//! Tests: whole-file output.

use super::*;

#[test]
fn process_file_hello_world() {
    let input = "\
use 'format.inc'

msg str 'Hello, World!'
msg_len = $ - msg

fn main () {
    // write(stdout, msg, msg_len)
    ret0 = 1            // sys_write
    r0 = 1              // fd = stdout
    r1 = msg            // buffer
    ret1 = msg_len      // length
    syscall

    // exit(0)
    ret0 = 60           // sys_exit
    r0 = 0              // code = 0
    syscall
}
";

    let output = process_file(input);

    // Check key parts of the output.
    assert!(output.starts_with("include 'format.inc'\n"));
    assert!(output.contains("format ELF64 executable 3\n"));
    assert!(output.contains("segment readable writeable\n"));
    assert!(output.contains("msg db 'Hello, World!'\n"));
    assert!(output.contains("msg_len = $ - msg\n"));
    assert!(output.contains("segment readable executable\n"));
    assert!(output.contains("entry _start\n_start:\n"));
    assert!(output.contains("    mov rax, 1"));
    assert!(output.contains("    mov rdi, 1"));
    assert!(output.contains("    mov rsi, msg"));
    assert!(output.contains("    mov rdx, msg_len"));
    // No `use` or `fn` or `}` in output.
    assert!(!output.contains("use "));
    assert!(!output.contains("fn "));
    assert!(!output.contains('}'));
    // Comments are `;` not `//`.
    assert!(!output.contains("//"));
    assert!(output.contains("; sys_write"));
}

#[test]
fn process_file_multiple_functions() {
    let input = "\
use 'format.inc'

msg str 'Hi'

fn helper () {
    ret0 = 1
}

fn main () {
    ret0 = 60
    r0 = 0
    syscall
}
";

    let output = process_file(input);
    assert!(output.contains("helper:\n"));
    assert!(output.contains("entry _start\n_start:\n"));
    // Both functions' bodies in code segment.
    assert!(output.contains("segment readable executable\n"));
    // Data in data segment.
    assert!(output.contains("segment readable writeable\n"));
    assert!(output.contains("msg db 'Hi'\n"));
}

#[test]
fn process_file_strips_legacy_directives() {
    let input = "\
use 'format.inc'

format ELF64 executable 3

segment readable writeable
msg str 'test'

segment readable executable

fn main () {
    syscall
}
";

    let output = process_file(input);
    // Should have exactly one of each auto-generated directive.
    assert_eq!(output.matches("format ELF64 executable 3").count(), 1);
    assert_eq!(output.matches("segment readable writeable").count(), 1);
    assert_eq!(output.matches("segment readable executable").count(), 1);
}
