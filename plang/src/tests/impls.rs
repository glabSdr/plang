//! Tests: `impl` blocks, constructors and methods.

use super::*;

#[test]
fn impl_constructor_basic() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn new() {
        Point {
            x: 10
            y: 20
        }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
    let output = process_file(input);
    // The instance is reserved memory, filled by the constructor.
    assert!(output.contains("\np Point\n"), "should reserve p, got:\n{}", output);
    assert!(output.contains("mov qword [rbx], 10"), "should store x, got:\n{}", output);
    assert!(output.contains("mov qword [rbx + 8], 20"), "should store y, got:\n{}", output);
}

#[test]
fn impl_method_call_standalone() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn set_x(val: i64) {
        self.x = val
    }

    fn new() {
        Point {
            x: 0
            y: 0
        }
    }
}

let p = Point.new()

fn main() {
    p.set_x(42)
    os.exit(0)
}
";
    let output = process_file(input);
    // Should produce a call to the mangled method name.
    assert!(output.contains("call Point_set_x"), "should call Point_set_x, got:\n{}", output);
    // First arg should be address of p.
    assert!(output.contains("mov rdi, p"), "should mov rdi, p, got:\n{}", output);
    // Second arg should be 42.
    assert!(output.contains("mov rsi, 42"), "should mov rsi, 42, got:\n{}", output);
}

#[test]
fn impl_method_call_as_value() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn get_x() {
        return self.x
    }

    fn new() {
        Point {
            x: 99
            y: 0
        }
    }
}

let p = Point.new()

fn main() {
    let v = p.get_x()
    os.exit(0)
}
";
    let output = process_file(input);
    // Should call the method and store result.
    assert!(output.contains("call Point_get_x"), "should call Point_get_x, got:\n{}", output);
    assert!(output.contains("mov rdi, p"), "should set rdi to p, got:\n{}", output);
    // Result stored from rax.
    assert!(output.contains("mov r8, rax"), "should mov result from rax, got:\n{}", output);
}

#[test]
fn impl_method_body_field_read() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn get_x() {
        return self.x
    }

    fn new() {
        Point { x: 0  y: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
    let output = process_file(input);
    // Method body should read field via callee-saved register [rbx].
    assert!(output.contains("mov rax, [rbx]"), "get_x body should read [rbx], got:\n{}", output);
}

#[test]
fn impl_method_body_field_write() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn set_x(val: i64) {
        self.x = val
    }

    fn new() {
        Point { x: 0  y: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
    let output = process_file(input);
    // Method body should write to field via callee-saved registers.
    // self → rbx, val → rbp. x at offset 0 → [rbx].
    assert!(output.contains("mov [rbx], rbp"), "set_x body should write [rbx], rbp, got:\n{}", output);
}

#[test]
fn impl_epilogue_callee_saved() {
    let input = "\
struct Point {
    x: i64
}

impl Point {
    fn get_x() {
        return self.x
    }

    fn new() {
        Point { x: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
    let output = process_file(input);
    // Method should have epilogue with pop + ret.
    assert!(output.contains("push rbx"), "should push rbx, got:\n{}", output);
    assert!(output.contains(".Point_get_x_epilogue:"), "should have epilogue label, got:\n{}", output);
    assert!(output.contains("pop rbx"), "should pop rbx, got:\n{}", output);
}

#[test]
fn impl_second_field_offset() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn get_y() {
        return self.y
    }

    fn new() {
        Point { x: 0  y: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
    let output = process_file(input);
    // y is second field at offset 8 → [rbx + 8].
    assert!(output.contains("[rbx + 8]"), "get_y should read [rbx + 8], got:\n{}", output);
}

#[test]
fn impl_constructor_self_syntax() {
    let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn new() {
        Self {
            x: 5
            y: 15
        }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
    let output = process_file(input);
    // Self {} should work the same as Point {}.
    assert!(output.contains("mov qword [rbx], 5"), "should store x, got:\n{}", output);
    assert!(output.contains("mov qword [rbx + 8], 15"), "should store y, got:\n{}", output);
}

#[test]
fn impl_no_method_collision() {
    // Built-in .len() should still work and not be treated as a method call.
    let input = "\
struct Msg {
    text: &str
}

impl Msg {
    fn get_text() {
        return self.text
    }

    fn new() {
        Msg { text: &\"hi\" }
    }
}

let m = Msg.new()

fn main() {
    let s: str = \"hello\"
    let n = s.len()
    os.exit(0)
}
";
    let output = process_file(input);
    // .len() should produce a constant, not a method call.
    assert!(!output.contains("call Msg_len"), ".len() should not become a method call, got:\n{}", output);
}

#[test]
fn impl_multiple_methods() {
    let input = "\
struct Counter {
    val: i64
}

impl Counter {
    fn get() {
        return self.val
    }

    fn set(v: i64) {
        self.val = v
    }

    fn new() {
        Counter { val: 0 }
    }
}

let c = Counter.new()

fn main() {
    c.set(100)
    let x = c.get()
    os.exit(0)
}
";
    let output = process_file(input);
    assert!(output.contains("call Counter_set"), "should call Counter_set, got:\n{}", output);
    assert!(output.contains("call Counter_get"), "should call Counter_get, got:\n{}", output);
    assert!(output.contains("mov qword [rbx], 0"), "should init val to 0, got:\n{}", output);
}

const CELL: &str = "\
struct Cell {
    v: i64
}
impl Cell {
    fn get() {
        return self.v
    }
    fn plus(n: i64) {
        let old = self.get()
        self.get()
    }
}
";

#[test]
fn methods_of_self_and_of_arguments() {
    let output = process_file(&format!("{CELL}\
fn f(c: &Cell, k: i64) {{
    let r: i64 = c.plus(k)
    c.get()
}}
"));
    // `self` and `c` are both the first argument, held in rbx.
    assert_eq!(output.matches("    mov rdi, rbx\n    call Cell_get\n").count(), 3, "got:\n{}", output);
    assert!(output.contains("    mov rdi, rbx\n    mov rsi, rbp\n    call Cell_plus\n    mov r8, rax\n"), "got:\n{}", output);
}

#[test]
fn argument_hides_instance_of_another_type() {
    let output = process_file(&format!("{CELL}\
struct Other {{
    w: i64
}}
impl Other {{
    fn get() {{
        return self.w
    }}
}}
let c: Cell
fn f(c: &Other) {{
    c.get()
}}
"));
    assert!(output.contains("    mov rdi, rbx\n    call Other_get\n"), "got:\n{}", output);
}

#[test]
fn method_call_with_comment() {
    let output = process_file(&format!("{CELL}let c: Cell\nfn f() {{\n    c.plus(2)  // two, (more)\n}}\n"));
    assert!(output.contains("    mov rdi, c\n    mov rsi, 2\n    call Cell_plus"), "got:\n{}", output);
}
