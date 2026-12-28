//! Tests: struct definitions and instances.

use super::*;

#[test]
fn parse_struct_open_basic() {
    assert_eq!(parse_struct_open("struct Foo {"), Some("Foo".to_string()));
    assert_eq!(parse_struct_open("  struct Bar  {"), Some("Bar".to_string()));
    assert_eq!(parse_struct_open("struct MyStruct {"), Some("MyStruct".to_string()));
    assert_eq!(parse_struct_open("fn main () {"), None);
    assert_eq!(parse_struct_open("struct {"), None); // no name
}

#[test]
fn parse_struct_field_basic() {
    let f = parse_struct_field("    num: i64").unwrap();
    assert_eq!(f.name, "num");
    assert_eq!(f.ty, "i64");

    let f = parse_struct_field("ptr: &str").unwrap();
    assert_eq!(f.name, "ptr");
    assert_eq!(f.ty, "&str");

    let f = parse_struct_field("flag: u8").unwrap();
    assert_eq!(f.name, "flag");
    assert_eq!(f.ty, "u8");

    // Unknown type → None
    assert!(parse_struct_field("x: float").is_none());
}

#[test]
fn struct_def_to_fasm() {
    let sd = StructDef {
        name: "Point".to_string(),
        fields: vec![
            StructField { name: "x".to_string(), ty: "i64".to_string() },
            StructField { name: "y".to_string(), ty: "i64".to_string() },
        ],
    };
    let fasm = sd.to_fasm();
    assert!(fasm.contains("struc Point\n"));
    assert!(fasm.contains("    label .\n"));
    assert!(fasm.contains("    .x dq ?\n"));
    assert!(fasm.contains("    .y dq ?\n"));
    assert!(fasm.contains("end struc\n"));
}

#[test]
fn struct_definition_emitted() {
    let input = "\
struct HelloStruct {
    num_field: i64
    string_field: &str
}
";
    let output = process_file(input);
    assert!(output.contains("struc HelloStruct\n"));
    assert!(output.contains("    label .\n"));
    assert!(output.contains("    .num_field dq ?\n"));
    assert!(output.contains("    .string_field dq ?\n"));
    assert!(output.contains("end struc\n"));
}

#[test]
fn struct_with_all_types() {
    let input = "\
struct Mixed {
    a: u8
    b: i16
    c: u32
    d: i64
    e: &str
}
";
    let output = process_file(input);
    assert!(output.contains("    .a db ?\n"));
    assert!(output.contains("    .b dw ?\n"));
    assert!(output.contains("    .c dd ?\n"));
    assert!(output.contains("    .d dq ?\n"));
    assert!(output.contains("    .e dq ?\n"));
}

#[test]
fn struct_with_comment_in_field() {
    let input = "\
struct Foo {
    x: i64 // the x value
    y: i64
}
";
    let output = process_file(input);
    // Comments in field definitions are stripped; the struc emits clean fields.
    assert!(output.contains("    .x dq ?\n"));
    assert!(output.contains("    .y dq ?\n"));
}

#[test]
fn struct_instantiation_global() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

let origin: Point
";
    let output = process_file(input);
    // Struct definition present
    assert!(output.contains("struc Point\n"));
    // Instantiation in data segment
    assert!(output.contains("origin Point\n"));
}

#[test]
fn struct_instantiation_in_function() {
    let input = "\
struct Pair {
    a: i64
    b: i64
}

fn main () {
    let p: Pair
}
";
    let output = process_file(input);
    // Struct goes to data segment even when declared in a function.
    assert!(output.contains("p Pair\n"));
    // Struct definition
    assert!(output.contains("struc Pair\n"));
}

#[test]
fn struct_before_data_segment() {
    // Struct definitions appear between format and data segment.
    let input = "\
let x: i64 = 42

struct Foo {
    val: i32
}
";
    let output = process_file(input);
    let struc_pos = output.find("struc Foo").unwrap();
    let segment_pos = output.find("segment readable writeable").unwrap();
    assert!(struc_pos < segment_pos,
            "struc definition must come before data segment");
}

#[test]
fn struct_full_example() {
    let input = "\
use 'format.inc'

struct HelloStruct {
    num_field: i64
    string_field: &str
}

let msg: str = \"Hello\"

fn main () {
    let hs: HelloStruct
    os.exit(0)
}
";
    let output = process_file(input);
    // include
    assert!(output.contains("include 'format.inc'\n"));
    // struct def between format and segment
    assert!(output.contains("struc HelloStruct\n"));
    assert!(output.contains("    .num_field dq ?\n"));
    assert!(output.contains("    .string_field dq ?\n"));
    // data
    assert!(output.contains("msg db 'Hello'\n"));
    assert!(output.contains("hs HelloStruct\n"));
    // code
    assert!(output.contains("entry _start\n"));
}

#[test]
fn struct_field_of_unknown_type_is_reported() {
    let output = process_file("define N 4\nstruct S {\n    // comment\n    a: [i64, N]\n    b: i64\n}\n");
    assert!(output.contains("err 'struct S: unknown field type in: a: [i64, N]'"), "got:\n{}", output);
    assert_eq!(output.matches("err '").count(), 1, "got:\n{}", output);
}

#[test]
fn struct_array_of_unknown_length_is_reported() {
    let output = process_file("struct S {\n    a: [i64; N]\n}\n");
    assert!(output.contains("err 'struct S: the array length of field a"), "got:\n{}", output);
}
