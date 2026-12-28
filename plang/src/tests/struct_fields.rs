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

const PAIR: &str = "\
struct Pair {
    a: i64
    b: i64
}
impl Pair {
    fn find(other: &Self) {
        return other
    }
    fn mix(b: i64, other: &Self) {
        let a: i64 = 5
        self.a = a
        self.b = other.b
        let p: Self = self.find(other)
        self.a = p.b
        p.find(self)
    }
}
";

#[test]
fn fields_of_several_pointers() {
    let output = process_file(PAIR);
    for expected in [
        "    mov [rbx], r8\n",                                      // self.a = a
        "    mov rax, [r12 + 8]\n    mov [rbx + 8], rax\n",         // self.b = other.b
        "    call Pair_find\n    mov r9, rax\n",                   // let p: Self = ...
        "    mov rax, [r9 + 8]\n    mov [rbx], rax\n",             // self.a = p.b
        "    mov rdi, r9\n    mov rsi, rbx\n    call Pair_find\n", // p.find(self)
    ] {
        assert!(output.contains(expected), "missing {:?}, got:\n{}", expected, output);
    }
}

#[test]
fn self_type_is_kept_in_quotes_and_comments() {
    let output = process_file("\
struct T {
    x: i64
}
impl T {
    fn show() {
        let s: str = \"Self\" // Self
        let t: Self = Self.new() // Self
    }
    fn new() {
        Self { x: 1 }
    }
}
");
    assert!(output.contains("s db 'Self'"), "got:\n{}", output);
    assert!(output.contains("\nt T\n") && output.contains("call T_new\n"), "got:\n{}", output);
}

#[test]
fn field_name_may_begin_a_method_name() {
    let output = process_file("\
struct S {
    size: i64
}
impl S {
    fn size_or_zero() {
        return self.size
    }
    fn f() {
        self.size_or_zero()
    }
}
");
    assert!(output.contains("    mov rdi, rbx\n    call S_size_or_zero\n"), "got:\n{}", output);
    assert!(output.contains("mov rax, [rbx]\n"), "got:\n{}", output);
}

#[test]
fn methods_may_contain_non_ascii_text() {
    let output = process_file("\
struct S {
    size: i64
}
impl S {
    fn f(n: i64) {
        let text: str = \"\u{43f}\u{440}\u{438}\"
        self.size += n // \u{43f}
    }
}
");
    assert!(output.contains("text db '\u{43f}\u{440}\u{438}'"), "got:\n{}", output);
}

#[test]
fn names_in_quotes_are_not_replaced() {
    let output = process_file("\
struct S {
    size: i64
}
fn f(s: &S, n: i64) {
    let text: str = \"size of r0 n\\n\"
    ret0 = 'n'
    if n == 's' {
        panic(\"n size\")
    }
}
");
    assert!(output.contains("text db 'size of r0 n', 10"), "got:\n{}", output);
    assert!(output.contains("    mov rax, 'n'\n    cmp rbp, 's'\n"), "got:\n{}", output);
    assert!(output.contains("db 'n size'"), "got:\n{}", output);
}
