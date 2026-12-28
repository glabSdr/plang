//! Tests: the destructor `destroy`.

use super::*;

const FILE: &str = "\
struct File {
    fd: i64
    tag: u8
    buf: [u16; 4]
}
impl File {
    fn destroy(code: i64) {
        if code == 0 {
            return
        }
        ret0 = self.fd
    }
}
let file: File
let file2: File
";

fn in_main(body: &str) -> String {
    process_file(&format!("{FILE}fn main() {{\n{body}    os.exit(0)\n}}\n"))
}

#[test]
fn destructor_clears_the_instance_on_every_path() {
    let output = in_main("    file.destroy(1)\n");
    assert!(output.contains("    mov rdi, file\n    mov rsi, 1\n    call File_destroy\n"), "got:\n{}", output);
    assert!(output.contains("    jmp .File_destroy_epilogue\n"), "got:\n{}", output);
    assert!(
        output.contains(
            ".File_destroy_epilogue:\n    push rax\n    mov rdi, rbx\n    mov rcx, 17\n    xor rax, rax\n    rep stosb\n    pop rax\n    pop rbp\n    pop rbx\n    ret\n"
        ),
        "got:\n{}", output
    );
}

#[test]
fn use_after_destroy_is_reported() {
    let message = "err 'file is used after file.destroy'";
    assert!(in_main("    file.destroy(1)\n    ret0 = [file.fd]\n").contains(message));
    assert!(in_main("    file.destroy(1)\n    file.destroy(1)\n").contains(message));
    assert!(in_main("    let v = file.destroy(1) // file\n    g(file)\n").contains(message));
}

#[test]
fn other_names_are_not_reported() {
    let output = in_main(
        "    file.destroy(1) // file\n    // file\n    ret0 = [file2.fd]\n    let s: str = \"the file\"\n    file2.destroy(0)\n",
    );
    assert!(!output.contains("err '"), "got:\n{}", output);
}

#[test]
fn check_ends_with_the_block() {
    let output = in_main(
        "    if ret0 == 1 {\n        file.destroy(1)\n    } else {\n        ret0 = [file.fd]\n    }\n    file.destroy(1)\n",
    );
    assert!(!output.contains("err '"), "got:\n{}", output);
    let inner = in_main("    file.destroy(1)\n    if ret0 == 1 {\n        ret0 = 2\n    }\n    ret0 = [file.fd]\n");
    assert!(inner.contains("err 'file is used after"), "got:\n{}", inner);
}

#[test]
fn missing_destructor_is_reported() {
    let output = process_file("struct A {\n    x: i64\n}\nlet a: A\nfn main() {\n    a.destroy()\n    os.exit(0)\n}\n");
    assert!(output.contains("err 'A has no destructor destroy'"), "got:\n{}", output);
}
