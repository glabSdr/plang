//! Tests: a complete user program.

use super::*;

#[test]
fn full_user_example() {
    let input = "\
use 'format.inc'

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

    let hs_2: HelloStruct {
        num_field: 2
        string_field: &\"HI\"
    }

    print(1, &hs)
    print(1, &hs_2)
    os.exit(0)
}

fn print (fd: i64, hs: &HelloStruct) {
    os.write(fd, string_field, num_field)
    return
}
";
    let output = process_file(input);

    // Struct definition
    assert!(output.contains("struc HelloStruct\n"));
    assert!(output.contains("    .num_field dq ?\n"));
    assert!(output.contains("    .string_field dq ?\n"));

    // Data segment
    assert!(output.contains("msg db 'Hello, World!'\n"));
    assert!(output.contains("hs HelloStruct\n"));
    assert!(output.contains("hs_2 HelloStruct\n"));
    assert!(output.contains("__anon_str_0 db 'HI'\n"));

    // hs initialization
    assert!(output.contains("mov qword [hs.num_field], __msg_len\n"));

    // hs_2 initialization
    assert!(output.contains("mov qword [hs_2.num_field], 2\n"));
    assert!(output.contains("mov qword [hs_2.string_field], __anon_str_0\n"));

    // print function: with callee-saved regs:
    // fd → rbx, hs → rbp. Fields: num_field=[rbp], string_field=[rbp+8]
    assert!(output.contains("mov rdx, [rbp]"), "rdx should get num_field, got:\n{}", output);
    assert!(output.contains("mov rsi, [rbp + 8]"), "rsi should get string_field, got:\n{}", output);

    // print calls
    assert!(output.contains("call print\n"));

    // No `//` in output
    assert!(!output.contains("//"));
}
