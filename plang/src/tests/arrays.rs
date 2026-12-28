//! Tests: static buffers and array types.

use super::*;

#[test]
fn parse_array_type_basic() {
    let arr = parse_array_type("[u8; 1024]").unwrap();
    assert_eq!(arr.element_type, "u8");
    assert_eq!(arr.directive, "db");
    assert_eq!(arr.element_size, 1);
    assert_eq!(arr.count, 1024);
}

#[test]
fn parse_array_type_u64() {
    let arr = parse_array_type("[u64; 16]").unwrap();
    assert_eq!(arr.element_type, "u64");
    assert_eq!(arr.directive, "dq");
    assert_eq!(arr.element_size, 8);
    assert_eq!(arr.count, 16);
}

#[test]
fn parse_array_type_i32() {
    let arr = parse_array_type("[i32; 256]").unwrap();
    assert_eq!(arr.directive, "dd");
    assert_eq!(arr.element_size, 4);
    assert_eq!(arr.count, 256);
}

#[test]
fn parse_array_type_invalid() {
    assert!(parse_array_type("u8").is_none());
    assert!(parse_array_type("[u8; 0]").is_none());
    assert!(parse_array_type("[string; 10]").is_none());
    assert!(parse_array_type("[u8]").is_none());
}

#[test]
fn parse_array_init_basic() {
    let (fill, count) = parse_array_init("[0; 1024]").unwrap();
    assert_eq!(fill, "0");
    assert_eq!(count, 1024);
}

#[test]
fn parse_array_init_nonzero() {
    let (fill, count) = parse_array_init("[0xFF; 512]").unwrap();
    assert_eq!(fill, "0xFF");
    assert_eq!(count, 512);
}

#[test]
fn emit_array_data_zeroed() {
    let arr = parse_array_type("[u8; 1024]").unwrap();
    let result = emit_array_data("buf", &arr, "[0; 1024]");
    assert_eq!(result, "buf db 1024 dup(0)");
}

#[test]
fn emit_array_data_no_value() {
    let arr = parse_array_type("[u8; 256]").unwrap();
    let result = emit_array_data("buf", &arr, "");
    assert_eq!(result, "buf rb 256");
}

#[test]
fn emit_array_data_fill_value() {
    let arr = parse_array_type("[u16; 64]").unwrap();
    let result = emit_array_data("buf", &arr, "[0xFF; 64]");
    assert_eq!(result, "buf dw 64 dup(0xFF)");
}

#[test]
fn global_array_let() {
    let input = "let buf: [u8; 1024] = [0; 1024]";
    let output = process_file(input);
    assert!(output.contains("buf db 1024 dup(0)"), "global array: {}", output);
}

#[test]
fn global_array_no_value() {
    let input = "let buf: [u8; 256]";
    let output = process_file(input);
    assert!(output.contains("buf rb 256"), "global array no value: {}", output);
}

#[test]
fn array_in_function() {
    let input = r#"fn main() {
    let buf: [u8; 512] = [0; 512]
    os.exit(0)
}"#;
    let output = process_file(input);
    assert!(output.contains("buf db 512 dup(0)"), "array in data: {}", output);
    // Should get a register pointing to the buffer
    assert!(output.contains("lea") || output.contains("mov"), "should load address: {}", output);
}

#[test]
fn struct_with_array_field() {
    let input = r#"struct Buffer {
    data: [u8; 1024]
    len: u64
}"#;
    let output = process_file(input);
    assert!(output.contains("db 1024 dup ?"), "struct array field: {}", output);
    assert!(output.contains(".data db 1024 dup ?"), "named array field: {}", output);
    assert!(output.contains(".len dq ?"), "normal field after array: {}", output);
}

#[test]
fn struct_field_directive_array() {
    let result = struct_field_directive("[u8; 128]");
    assert!(result.is_some());
    let (dir, size) = result.unwrap();
    assert_eq!(dir, "db");
    assert_eq!(size, 128);
}

#[test]
fn struct_field_directive_array_u64() {
    let result = struct_field_directive("[u64; 10]");
    assert!(result.is_some());
    let (dir, size) = result.unwrap();
    assert_eq!(dir, "dq");
    assert_eq!(size, 80); // 8 * 10
}
