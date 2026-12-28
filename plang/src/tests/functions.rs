//! Tests: function declarations and dropped directives.

use super::*;

#[test]
fn fn_decl_basic() {
    assert_eq!(process_line("fn my_func () {"), "my_func:");
}

#[test]
fn fn_main_becomes_entry_start() {
    assert_eq!(process_line("fn main () {"), "entry _start\n_start:");
}

#[test]
fn entry_start_stripped() {
    assert_eq!(process_line("entry _start"), "");
}

#[test]
fn segment_stripped() {
    assert_eq!(process_line("segment readable writeable"), "");
    assert_eq!(process_line("segment readable executable"), "");
}

#[test]
fn format_stripped() {
    assert_eq!(process_line("format ELF64 executable 3"), "");
}

#[test]
fn use_to_include() {
    assert_eq!(process_line("use 'format.inc'"), "include 'format.inc'");
}

#[test]
fn fn_decl_with_indent() {
    // Indentation is not preserved on fn decls (labels are top-level).
    assert_eq!(process_line("    fn helper () {"), "helper:");
}

#[test]
fn fn_decl_spacing_variants() {
    // Various whitespace around parens.
    assert_eq!(process_line("fn foo() {"), "foo:");
    assert_eq!(process_line("fn foo () {"), "foo:");
    assert_eq!(process_line("fn foo (  ) {"), "foo:");
}

#[test]
fn fn_decl_with_comment() {
    assert_eq!(
        process_line("fn _start () { // entry point"),
        "_start: ; entry point"
    );
}

#[test]
fn closing_brace() {
    assert_eq!(process_line("}"), "");
    assert_eq!(process_line("  }"), "");
}

#[test]
fn not_fn_decl() {
    // `fn` inside a word should not trigger.
    assert_eq!(process_line("call my_fn"), "call my_fn");
}
