//! Tests: struct literals with values.

use super::*;

#[test]
fn struct_init_with_numeric_value() {
    let input = "\
struct Foo {
    x: i64
}

fn main () {
    let f: Foo {
        x: 42
    }
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("f Foo\n"));
    assert!(output.contains("mov qword [f.x], 42\n"));
}

#[test]
fn struct_init_with_address_of() {
    let input = "\
struct Foo {
    ptr: &str
}

fn main () {
    let msg: str = \"Hello\"
    let f: Foo {
        ptr: &msg
    }
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("msg db 'Hello'\n"));
    assert!(output.contains("f Foo\n"));
    // msg is a local → l1 → r8; &msg → r8 (stripped &, resolved through locals).
    assert!(output.contains("mov qword [f.ptr], r8\n"));
}

#[test]
fn struct_init_with_len() {
    let input = "\
struct Foo {
    size: i64
}

fn main () {
    let msg: str = \"Hi\"
    let f: Foo {
        size: msg.len()
    }
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("msg db 'Hi'\n"));
    // .len() should create a constant after msg data line.
    assert!(output.contains("__msg_len = $ - msg\n"));
    assert!(output.contains("mov qword [f.size], __msg_len\n"));
}

#[test]
fn struct_init_anonymous_string() {
    let input = "\
struct Foo {
    ptr: &str
}

fn main () {
    let f: Foo {
        ptr: &\"HI\"
    }
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("__anon_str_0 db 'HI'\n"));
    assert!(output.contains("mov qword [f.ptr], __anon_str_0\n"));
}

#[test]
fn struct_init_multiple_fields() {
    let input = "\
struct HelloStruct {
    num_field: i64
    string_field: &str
}

fn main () {
    let msg: str = \"Hello, World!\"
    let hs: HelloStruct {
        num_field: msg.len()
        string_field: &msg
    }
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("hs HelloStruct\n"));
    assert!(output.contains("__msg_len = $ - msg\n"));
    assert!(output.contains("mov qword [hs.num_field], __msg_len\n"));
    // msg → l1 → r8
    assert!(output.contains("mov qword [hs.string_field], r8\n"));
}

#[test]
fn struct_init_two_instances() {
    let input = "\
struct Pair {
    a: i64
    b: i64
}

fn main () {
    let p1: Pair {
        a: 1
        b: 2
    }
    let p2: Pair {
        a: 3
        b: 4
    }
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("p1 Pair\n"));
    assert!(output.contains("p2 Pair\n"));
    assert!(output.contains("mov qword [p1.a], 1\n"));
    assert!(output.contains("mov qword [p1.b], 2\n"));
    assert!(output.contains("mov qword [p2.a], 3\n"));
    assert!(output.contains("mov qword [p2.b], 4\n"));
}

#[test]
fn struct_init_anon_string_counter() {
    let input = "\
struct S {
    p: &str
}

fn main () {
    let a: S {
        p: &\"AA\"
    }
    let b: S {
        p: &\"BB\"
    }
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("__anon_str_0 db 'AA'\n"));
    assert!(output.contains("__anon_str_1 db 'BB'\n"));
}
