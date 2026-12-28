//! Tests: recursive inclusion of `.p` files.

use super::*;

#[test]
fn use_p_file_transpiles_inline() {
    use std::fs;
    use std::path::Path;
    let dir = Path::new("/tmp/plang_test_use_p");
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir.join("lib")).unwrap();

    // Create a .p dependency
    fs::write(dir.join("lib/helper.p"), r#"
fn helper() {
    syscall(60, 0)
}
"#).unwrap();

    // Create the main file
    let main_src = r#"use "lib/helper.p"

fn main() {
    helper()
}
"#;
    let output = process_file_with_base(main_src, Some(dir));
    // Should NOT contain `include`
    assert!(!output.contains("include"), "should not have include for .p files, got:\n{}", output);
    // Should contain the transpiled helper function
    assert!(output.contains("helper:"), "should contain helper function, got:\n{}", output);
    assert!(output.contains("syscall"), "should contain syscall from helper, got:\n{}", output);
    // Should contain _start from main
    assert!(output.contains("_start:"), "should contain _start, got:\n{}", output);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn use_p_file_deduplication() {
    use std::fs;
    use std::path::Path;
    let dir = Path::new("/tmp/plang_test_dedup");
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).unwrap();

    fs::write(dir.join("dep.p"), r#"
let dep_msg: str = "dep"
fn dep_fn() {
    syscall(60, 0)
}
"#).unwrap();

    let main_src = r#"use "dep.p"
use "dep.p"
use "dep.p"

fn main() {
    dep_fn()
}
"#;
    let output = process_file_with_base(main_src, Some(dir));
    // dep_fn should appear exactly once
    let count = output.matches("dep_fn:").count();
    assert_eq!(count, 1, "dep_fn should appear exactly once, got {} in:\n{}", count, output);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn use_inc_file_stays_include() {
    // Non-.p files should still emit `include`
    let output = process_line("use 'macros.inc'");
    assert_eq!(output, "include 'macros.inc'");
}

#[test]
fn use_p_recursive_import() {
    use std::fs;
    use std::path::Path;
    let dir = Path::new("/tmp/plang_test_recursive");
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir.join("lib")).unwrap();

    // base.p has no deps
    fs::write(dir.join("lib/base.p"), r#"
fn base_exit() {
    syscall(60, 0)
}
"#).unwrap();

    // mid.p depends on base.p
    fs::write(dir.join("lib/mid.p"), r#"use "base.p"

fn mid_fn() {
    base_exit()
}
"#).unwrap();

    // main uses mid.p and also base.p directly
    let main_src = r#"use "lib/mid.p"
use "lib/base.p"

fn main() {
    mid_fn()
}
"#;
    let output = process_file_with_base(main_src, Some(dir));
    assert!(!output.contains("include"), "no include for .p, got:\n{}", output);
    assert!(output.contains("base_exit:"), "should have base_exit, got:\n{}", output);
    assert!(output.contains("mid_fn:"), "should have mid_fn, got:\n{}", output);
    // base_exit only once despite being used by both mid.p and main
    let count = output.matches("base_exit:").count();
    assert_eq!(count, 1, "base_exit once, got {} in:\n{}", count, output);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn use_p_struct_merged() {
    use std::fs;
    use std::path::Path;
    let dir = Path::new("/tmp/plang_test_struct_merge");
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).unwrap();

    fs::write(dir.join("types.p"), r#"
struct Vec2 {
    x: i64
    y: i64
}
"#).unwrap();

    let main_src = r#"use "types.p"

let pt: Vec2

fn main() {
    pt.x = 10
}
"#;
    let output = process_file_with_base(main_src, Some(dir));
    assert!(output.contains("struc Vec2"), "should have Vec2 struct def, got:\n{}", output);
    assert!(!output.contains("include"), "no include for .p, got:\n{}", output);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn methods_and_instances_are_known_in_all_files() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("plang_test_methods_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // The size of `pad` is defined by the main file.
    fs::write(dir.join("cell.p"), "\
struct Cell {
    pad: [u8; PAD]
    v: i64
}
impl Cell {
    fn new(v: i64) {
        Self { v: v }
    }
    fn get() {
        return self.v
    }
}
let shared: Cell = Cell.new(1)
").unwrap();
    // Has no `use` and relies on files merged before it.
    fs::write(dir.join("user.p"), "\
fn read() {
    let v = shared.get()
    return v
}
").unwrap();
    let output = process_file_with_base("\
define PAD 5
use \"cell.p\"
use \"user.p\"
let own: Cell
fn main() {
    own.get()
    shared.get()
    os.exit(0)
}
", Some(&dir));
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(output.matches("    mov rdi, shared\n    call Cell_get\n").count(), 2, "got:\n{}", output);
    assert!(output.contains("    mov rdi, own\n    call Cell_get\n"), "got:\n{}", output);
    assert!(output.contains("mov rax, [rbx + 5]"), "wrong offset, got:\n{}", output);
}
