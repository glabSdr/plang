//! Tests: register renaming.

use super::*;

#[test]
fn basic_replacements() {
    assert_eq!(rename_registers("mov r0, r1"), "mov rdi, rsi");
    assert_eq!(rename_registers("mov ret0, ret1"), "mov rax, rdx");
}

#[test]
fn no_partial_match() {
    assert_eq!(rename_registers("r01"), "r01");
    assert_eq!(rename_registers("str0"), "str0");
    assert_eq!(rename_registers("xr0y"), "xr0y");
    assert_eq!(rename_registers("ret0x"), "ret0x");
    assert_eq!(rename_registers("aret0"), "aret0");
}

#[test]
fn boundary_with_punctuation() {
    assert_eq!(rename_registers("[r0]"), "[rdi]");
    assert_eq!(rename_registers("r0,r1"), "rdi,rsi");
    assert_eq!(rename_registers("r0+r1"), "rdi+rsi");
    assert_eq!(rename_registers("(ret0)"), "(rax)");
}

#[test]
fn start_and_end_of_line() {
    assert_eq!(rename_registers("r0"), "rdi");
    assert_eq!(rename_registers("ret1"), "rdx");
}

#[test]
fn local_registers() {
    assert_eq!(rename_registers("mov l0, l1"), "mov r11, r8");
    assert_eq!(rename_registers("add l2, l3"), "add r9, r10");
}

#[test]
fn local_no_partial() {
    assert_eq!(rename_registers("l10"), "l10");
    assert_eq!(rename_registers("xl1"), "xl1");
    assert_eq!(rename_registers("val0"), "val0");
}
