//! Tests: data type keywords and comments.

use super::*;

#[test]
fn str_to_db_crlf() {
    assert_eq!(process_line("str 'Hello'"), "db 'Hello'");
    assert_eq!(
        process_line("msg str 'Hello'"),
        "msg db 'Hello'"
    );
}

#[test]
fn str_with_label_and_comment() {
    assert_eq!(
        process_line("greeting str 'Hi'  // a greeting"),
        "greeting db 'Hi'  ; a greeting"
    );
}

#[test]
fn i64_to_dq() {
    assert_eq!(process_line("i64 10"), "dq 10");
    assert_eq!(process_line("count i64 10"), "count dq 10");
    assert_eq!(process_line("    i64 0xFF"), "    dq 0xFF");
}

#[test]
fn all_int_types() {
    assert_eq!(process_line("i8 42"), "db 42");
    assert_eq!(process_line("u8 42"), "db 42");
    assert_eq!(process_line("i16 1000"), "dw 1000");
    assert_eq!(process_line("u16 1000"), "dw 1000");
    assert_eq!(process_line("i32 100000"), "dd 100000");
    assert_eq!(process_line("u32 100000"), "dd 100000");
    assert_eq!(process_line("u64 0"), "dq 0");
}

#[test]
fn data_type_no_partial() {
    // "i64" inside "mi64" or "i640" should NOT match.
    assert_eq!(process_line("mi64 10"), "mi64 10");
    assert_eq!(process_line("i640 10"), "i640 10");
}

#[test]
fn slash_in_string_not_comment() {
    // `//` inside quotes is part of the string, not a comment.
    assert_eq!(
        process_line("msg str 'http://x'"),
        "msg db 'http://x'"
    );
}

#[test]
fn semicolon_passthrough() {
    // A bare semicolon in code (no `//`) is NOT a comment in .p syntax.
    // It passes through as-is (fasm uses it for other things).
    assert_eq!(process_line("db 'a;b'"), "db 'a;b'");
}

#[test]
fn comment_converted() {
    // `//` becomes `;` in output.
    assert_eq!(process_line("nop // do nothing"), "nop ; do nothing");
    assert_eq!(process_line("// full line comment"), "; full line comment");
}
