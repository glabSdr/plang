//! Tests: struct instances created with `let name: Name = Name.new(args)`.

use super::*;

const POINT: &str = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn new(x: i64, y: i64) {
        let sum = x + y
        Self {
            x: x
            y: sum
        }
    }
}
";

/// Lines of `output` between `_start:` and the first line of `main`'s own code.
fn start_code(output: &str) -> &str {
    output.split("_start:\n").nth(1).expect("no _start")
}

#[test]
fn instance_is_reserved_and_initialized_before_main() {
    let output = process_file(&format!(
        "{POINT}let p: Point = Point.new(1, 2)\nfn main() {{\n    os.exit(0)\n}}\n"
    ));
    assert!(output.contains("\np Point\n"), "got:\n{}", output);
    assert!(!output.contains("p.x dq"), "got:\n{}", output);
    assert!(
        start_code(&output).starts_with(
            "    mov rdi, p\n    mov rsi, 1\n    mov rdx, 2\n    call Point_new\n    mov rax, 60\n"
        ),
        "got:\n{}", output
    );
    assert!(output.contains("Point_new:\n    push rbx\n    push rbp\n    push r12\n"), "got:\n{}", output);
    assert!(output.contains("    mov qword [rbx], rbp\n    mov qword [rbx + 8], r8\n"), "got:\n{}", output);
}

#[test]
fn instances_are_initialized_in_order_of_declaration() {
    let output = process_file(&format!(
        "{POINT}let b = Point.new(1, 2)\nlet a = Point.new(b, 4)\nfn main() {{\n    os.exit(0)\n}}\n"
    ));
    let start = start_code(&output);
    let first = start.find("mov rdi, b").expect("b is not initialized");
    let second = start.find("mov rdi, a").expect("a is not initialized");
    assert!(first < second, "got:\n{}", output);
    assert!(start.contains("mov rsi, b"), "got:\n{}", output);
}

#[test]
fn instances_follow_all_other_data() {
    let output = process_file(&format!(
        "{POINT}let p = Point.new(1, 2)\nlet n: i64 = 5\nfn main() {{\n    os.exit(0)\n}}\n"
    ));
    assert!(output.find("n dq 5").unwrap() < output.find("\np Point\n").unwrap(), "got:\n{}", output);
}

#[test]
fn unused_constructor_is_not_emitted() {
    let output = process_file(&format!("{POINT}let p: Point\nfn main() {{\n    os.exit(0)\n}}\n"));
    assert!(!output.contains("Point_new"), "got:\n{}", output);
}

#[test]
fn string_arguments_may_contain_commas() {
    let output = process_file(&format!(
        "{POINT}let p = Point.new(&\"a, b\", 2)\nfn main() {{\n    os.exit(0)\n}}\n"
    ));
    assert!(output.contains("__anon_str_0 db 'a, b'"), "got:\n{}", output);
    assert!(output.contains("mov rsi, __anon_str_0\n    mov rdx, 2\n"), "got:\n{}", output);
}

#[test]
fn stores_use_the_size_of_the_field() {
    let output = process_file("\
struct Mixed {
    tag: u8
    code: u16
    cells: [i32; 3]
}
impl Mixed {
    fn new(tag: i64) {
        Self { tag: tag, code: tag + 1  cells: [-1; 3] }
    }
}
let m = Mixed.new(7)
fn main() {
    os.exit(0)
}
");
    assert!(output.contains("    mov rcx, rbp\n    mov byte [rbx], cl\n"), "got:\n{}", output);
    assert!(
        output.contains("    mov rcx, rbp\n    add rcx, 1\n    mov word [rbx + 1], cx\n"),
        "got:\n{}", output
    );
    assert!(
        output.contains("    mov rax, -1\n    lea rdi, [rbx + 3]\n    mov rcx, 3\n    rep stosd\n"),
        "got:\n{}", output
    );
}

#[test]
fn mistakes_stop_the_assembler() {
    let main = "fn main() {\n    os.exit(0)\n}\n";
    let unknown = process_file(&format!("struct A {{\n    x: i64\n}}\nlet a: A = A.new()\n{main}"));
    assert!(unknown.contains("err 'A has no constructor new'"), "got:\n{}", unknown);

    let too_many = process_file(&format!("{POINT}let p = Point.new(1, 2, 3, 4, 5, 6)\n{main}"));
    assert!(too_many.contains("err 'p: new takes at most 5 arguments'"), "got:\n{}", too_many);

    let other_type = process_file(&format!("{POINT}let p: Other = Point.new(1, 2)\n{main}"));
    assert!(other_type.contains("err 'p: the declared type is not Point'"), "got:\n{}", other_type);

    let field = process_file(&format!("{}let p = Point.new(1, 2)\n{main}", POINT.replace("y: sum", "z: sum")));
    assert!(field.contains("err 'Point has no field z'"), "got:\n{}", field);
}

#[test]
fn local_instance_is_constructed_in_place() {
    let output = process_file(&format!("{POINT}\
fn f(a: i64) {{
    let k = 5
    let p: Point = Point.new(k, a)
}}
fn main() {{
    os.exit(0)
}}
"));
    assert!(output.contains("\np Point\n"), "got:\n{}", output);
    assert!(
        output.contains("    mov r8, 5\n    mov rdi, p\n    mov rsi, r8\n    mov rdx, rbx\n    call Point_new\n"),
        "got:\n{}", output
    );
    assert!(!start_code(&output).contains("mov rdi, p"), "got:\n{}", output);
}

#[test]
fn constructor_arguments_are_moved_in_a_safe_order() {
    let output = process_file(&format!("{POINT}\
fn f() {{
    let p = Point.new(7, r1)
}}
fn main() {{
    os.exit(0)
}}
"));
    // `rsi` is read before it is overwritten.
    assert!(output.contains("    mov rdx, rsi\n    mov rsi, 7\n"), "got:\n{}", output);
}

#[test]
fn missing_constructor_is_reported_inside_functions() {
    let output = process_file("struct A {\n    x: i64\n}\nfn main() {\n    let a = A.new()\n    os.exit(0)\n}\n");
    assert!(output.contains("    err 'A has no constructor new'\n    call A_new\n"), "got:\n{}", output);
}
