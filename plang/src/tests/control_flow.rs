//! Tests: conditions, loops, `match` and inline expressions.

use super::*;

#[test]
fn parse_condition_basic() {
    assert_eq!(parse_condition("r0 == 5"), Some(("r0".into(), "==".into(), "5".into())));
    assert_eq!(parse_condition("r1 != r2"), Some(("r1".into(), "!=".into(), "r2".into())));
    assert_eq!(parse_condition("r0 >= 10"), Some(("r0".into(), ">=".into(), "10".into())));
    assert_eq!(parse_condition("r0 <= r1"), Some(("r0".into(), "<=".into(), "r1".into())));
    assert_eq!(parse_condition("r0 > 0"), Some(("r0".into(), ">".into(), "0".into())));
    assert_eq!(parse_condition("r0 < 100"), Some(("r0".into(), "<".into(), "100".into())));
}

#[test]
fn parse_range_exclusive() {
    assert_eq!(parse_range("0..10"), Some(("0".into(), "10".into(), false)));
}

#[test]
fn parse_range_inclusive() {
    assert_eq!(parse_range("0..=10"), Some(("0".into(), "10".into(), true)));
}

#[test]
fn parse_range_with_vars() {
    assert_eq!(parse_range("r0..r1"), Some(("r0".into(), "r1".into(), false)));
}

#[test]
fn jump_for_inverse_ops() {
    assert_eq!(jump_for_inverse("=="), "jne");
    assert_eq!(jump_for_inverse("!="), "je");
    assert_eq!(jump_for_inverse("<"), "jge");
    assert_eq!(jump_for_inverse(">"), "jle");
    assert_eq!(jump_for_inverse(">="), "jl");
    assert_eq!(jump_for_inverse("<="), "jg");
}

#[test]
fn control_flow_loop_basic() {
    let input = r#"fn main() {
    loop {
        r0 = 1
        break
    }
}"#;
    let output = process_file(input);
    assert!(output.contains(".__loop_1:"), "should have loop start label");
    assert!(output.contains("jmp .__loop_end_2"), "break should jump to end");
    assert!(output.contains("jmp .__loop_1"), "loop end should jump back");
    assert!(output.contains(".__loop_end_2:"), "should have loop end label");
}

#[test]
fn control_flow_loop_continue() {
    let input = r#"fn main() {
    loop {
        continue
    }
}"#;
    let output = process_file(input);
    // continue should have TWO jmp to loop start: one from continue, one from loop end
    assert!(output.contains("jmp .__loop_1"), "continue should jump to start");
}

#[test]
fn control_flow_for_exclusive() {
    let input = r#"fn main() {
    for i in 0..10 {
        r0 = 1
    }
}"#;
    let output = process_file(input);
    assert!(output.contains("mov r8, 0") || output.contains("mov r9, 0") || output.contains("mov r10, 0") || output.contains("mov r11, 0") || output.contains("mov rcx, 0"), "should init counter: {}", output);
    assert!(output.contains("cmp"), "should compare counter");
    assert!(output.contains("jge .__for_end_"), "exclusive range uses jge");
    assert!(output.contains("inc"), "should increment counter");
}

#[test]
fn control_flow_for_inclusive() {
    let input = r#"fn main() {
    for i in 0..=10 {
        r0 = 1
    }
}"#;
    let output = process_file(input);
    assert!(output.contains("jg .__for_end_"), "inclusive range uses jg: {}", output);
}

#[test]
fn control_flow_if_basic() {
    let input = r#"fn main() {
    if r0 == 5 {
        r1 = 1
    }
}"#;
    let output = process_file(input);
    assert!(output.contains("cmp rdi, 5"), "should compare r0 (rdi) with 5: {}", output);
    assert!(output.contains("jne .__else_"), "== condition should use jne (inverse): {}", output);
}

#[test]
fn control_flow_if_else() {
    let input = r#"fn main() {
    if r0 == 1 {
        r1 = 10
    } else {
        r1 = 20
    }
}"#;
    let output = process_file(input);
    assert!(output.contains("cmp rdi, 1"), "should compare: {}", output);
    assert!(output.contains("jne"), "should jump to else on !=: {}", output);
    assert!(output.contains("jmp .__if_end_"), "true branch should jump over else: {}", output);
}

#[test]
fn control_flow_if_else_if_else() {
    let input = r#"fn main() {
    if r0 == 1 {
        r1 = 10
    } else if r0 == 2 {
        r1 = 20
    } else {
        r1 = 30
    }
}"#;
    let output = process_file(input);
    // Should have multiple compare instructions
    let cmp_count = output.matches("cmp rdi,").count();
    assert!(cmp_count >= 2, "should have at least 2 comparisons, got {}: {}", cmp_count, output);
}

#[test]
fn control_flow_match_basic() {
    let input = r#"fn main() {
    match r0 {
        1 => {
            r1 = 10
        }
        2 => {
            r1 = 20
        }
        _ => {
            r1 = 0
        }
    }
}"#;
    let output = process_file(input);
    assert!(output.contains("cmp rdi, 1"), "should compare with first arm: {}", output);
    assert!(output.contains("cmp rdi, 2"), "should compare with second arm: {}", output);
    assert!(output.contains(".__match_end_"), "should have match end label: {}", output);
}

#[test]
fn control_flow_nested_if_in_loop() {
    let input = r#"fn main() {
    loop {
        if r0 == 0 {
            break
        }
    }
}"#;
    let output = process_file(input);
    // break inside if inside loop should jump to loop's end
    assert!(output.contains(".__loop_1:"), "should have loop start: {}", output);
    assert!(output.contains(".__loop_end_2:"), "should have loop end: {}", output);
    // The break's jmp target should be the loop_end label
    assert!(output.contains("jmp .__loop_end_2"), "break should target loop end: {}", output);
}

#[test]
fn inline_expr_addition() {
    let result = transform_inline_expr("    ", "rdi", "rsi + rdx");
    assert!(result.is_some());
    let code = result.unwrap();
    assert!(code.contains("mov rdi, rsi"));
    assert!(code.contains("add rdi, rdx"));
}

#[test]
fn inline_expr_subtraction() {
    let result = transform_inline_expr("    ", "rdi", "rsi - 5");
    assert!(result.is_some());
    let code = result.unwrap();
    assert!(code.contains("mov rdi, rsi"));
    assert!(code.contains("sub rdi, 5"));
}

#[test]
fn inline_expr_multiplication() {
    let result = transform_inline_expr("    ", "rdi", "rsi * 3");
    assert!(result.is_some());
    let code = result.unwrap();
    assert!(code.contains("mov rdi, rsi"), "should move lhs: {}", code);
    assert!(code.contains("imul rdi, 3"), "should multiply: {}", code);
}

#[test]
fn inline_expr_division() {
    let result = transform_inline_expr("    ", "rdi", "rsi / rdx");
    assert!(result.is_some());
    let code = result.unwrap();
    assert!(code.contains("mov rax, rsi"));
    assert!(code.contains("xor rdx, rdx"));
    assert!(code.contains("idiv"));
    assert!(code.contains("mov rdi, rax"));
}

#[test]
fn inline_expr_modulo() {
    let result = transform_inline_expr("    ", "rdi", "rsi % rdx");
    assert!(result.is_some());
    let code = result.unwrap();
    assert!(code.contains("idiv"));
    assert!(code.contains("mov rdi, rdx"), "modulo should return rdx");
}

#[test]
fn inline_expr_shift_left() {
    let result = transform_inline_expr("    ", "rdi", "rsi << 3");
    assert!(result.is_some());
    let code = result.unwrap();
    assert!(code.contains("shl rdi, 3"));
}

#[test]
fn inline_expr_bitwise_and() {
    let result = transform_inline_expr("    ", "rdi", "rsi & 0xFF");
    assert!(result.is_some());
    let code = result.unwrap();
    assert!(code.contains("and rdi, 0xFF"));
}

#[test]
fn inline_expr_in_process_file() {
    let input = r#"fn main() {
    r0 = r1 + ret1
}"#;
    let output = process_file(input);
    assert!(output.contains("mov rdi, rsi"), "should move first operand: {}", output);
    assert!(output.contains("add rdi, rdx"), "should add second operand: {}", output);
}

#[test]
fn control_flow_for_break() {
    let input = r#"fn main() {
    for i in 0..100 {
        if r0 == 0 {
            break
        }
    }
}"#;
    let output = process_file(input);
    // break should target the for loop's end label
    let has_break_to_for_end = output.contains("jmp .__for_end_");
    assert!(has_break_to_for_end, "break should jump to for_end label: {}", output);
}

#[test]
fn control_flow_for_continue() {
    let input = r#"fn main() {
    for i in 0..10 {
        continue
    }
}"#;
    let output = process_file(input);
    // continue should increment counter and jump to for start
    assert!(output.contains("inc"), "continue should increment counter before jumping: {}", output);
    assert!(output.contains("jmp .__for_"), "continue should jump to for start: {}", output);
}

#[test]
fn control_flow_if_truthiness() {
    let input = r#"fn main() {
    if r0 {
        r1 = 1
    }
}"#;
    let output = process_file(input);
    assert!(output.contains("test rdi, rdi"), "single value should use test: {}", output);
    assert!(output.contains("jz"), "should jump to else on zero: {}", output);
}

#[test]
fn struct_fields_in_conditions() {
    let output = process_file("\
struct S {
    x: i64
    y: i64
    list: [i64; 4]
}
let n: i32 = 1
fn f(s: &S, i: i64) {
    if s.x > 1 {
        i++
    }
    if s.list[i] == -1 || s.x == s.y {
        i++
    }
    if s.y {
        i++
    }
    if s.y == i {
        i++
    }
    if [n] == 1 {
        i++
    }
    match s.y {
        2 => {
            i++
        }
    }
}
");
    for expected in [
        "    cmp qword [rbx], 1\n    jle ",
        "    cmp qword [rbx + 16 + rbp*8], -1\n    je ",
        "    mov r11, [rbx]\n    cmp r11, [rbx + 8]\n    jne ",
        "    cmp qword [rbx + 8], 0\n    jz ",
        "    cmp [rbx + 8], rbp\n    jne ",
        "    cmp [n], 1\n    jne ",
        "    cmp qword [rbx + 8], 2\n",
    ] {
        assert!(output.contains(expected), "missing {:?}, got:\n{}", expected, output);
    }
}
