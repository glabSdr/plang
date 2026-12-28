//! Tests: struct field access in functions.

use super::*;

#[test]
fn struct_field_offset_calculation() {
    let sd = StructDef {
        name: "Foo".to_string(),
        fields: vec![
            StructField { name: "a".to_string(), ty: "i64".to_string() },
            StructField { name: "b".to_string(), ty: "i64".to_string() },
            StructField { name: "c".to_string(), ty: "i32".to_string() },
        ],
    };
    assert_eq!(sd.field_offset("a"), Some(0));
    assert_eq!(sd.field_offset("b"), Some(8));
    assert_eq!(sd.field_offset("c"), Some(16));
    assert_eq!(sd.field_offset("unknown"), None);
}

#[test]
fn word_replace_basic() {
    assert_eq!(word_replace("hello world", "hello", "hi"), "hi world");
    assert_eq!(word_replace("ahello", "hello", "hi"), "ahello");
    assert_eq!(word_replace("x + y", "x", "[r0]"), "[r0] + y");
}

#[test]
fn utf8_comment_survives_rename() {
    // Cyrillic comment should not cause a panic.
    let input = "    r0 = 1 // Строковые данные";
    let result = rename_registers(input);
    assert!(result.contains("rdi"));
    assert!(result.contains("Строковые"));
}

#[test]
fn utf8_in_process_file() {
    let input = "fn main() {\n    // Привет мир\n    r0 = 42\n}";
    let output = process_file(input);
    assert!(output.contains("Привет мир"));
    assert!(output.contains("mov rdi, 42"));
}

#[test]
fn struct_field_replacement_in_fn() {
    let input = "\
struct HelloStruct {
    num_field: i64
    string_field: &str
}

fn print (fd: i64, hs: &HelloStruct) {
    os.write(fd, string_field, num_field)
    return
}
";
    let output = process_file(input);
    // With callee-saved registers:
    // fd → r0 → rbx (first callee-saved)
    // hs → r1 → rbp (second callee-saved)
    // num_field (offset 0) → [rbp]
    // string_field (offset 8) → [rbp + 8]
    // os.write(fd, string_field, num_field):
    //   rdi=rbx, rsi=[rbp+8], rdx=[rbp]
    assert!(output.contains("mov rdx, [rbp]"), "rdx should get num_field from [rbp], got:\n{}", output);
    assert!(output.contains("mov rsi, [rbp + 8]"), "rsi should get string_field from [rbp + 8], got:\n{}", output);
}

#[test]
fn struct_field_no_replacement_outside_fn() {
    let input = "\
struct Foo {
    x: i64
}

fn bar (n: i64) {
    ret0 = n
    return
}
";
    let output = process_file(input);
    // No struct params in fn bar, so `x` should not be replaced.
    assert!(!output.contains("[rdi]"));
}
