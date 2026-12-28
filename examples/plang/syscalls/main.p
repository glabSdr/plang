// System calls: results, a pipe and a call that has no `os.` name.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_pipe: str = "pipe:"
let t_written: str = "written:"
let t_received: str = "received:"
let t_uname: str = "uname:"

let message: str = "through a pipe\n"
let newline: str = "\n"
let ends: [i32; 2]
let received: [u8; 32]
let system: [u8; 390]

// Print a zero-terminated string.
fn print(text: &str) {
    let count = text.len()
    os.write(1, text, count)
}

// Print the name of a check and whether the value is the expected one.
fn check(title: &str, actual: i64, expected: i64) {
    print(title)
    if actual == expected {
        print(ok)
    } else {
        print(wrong)
    }
}

fn transfer(read_end: i64, write_end: i64) {
    os.write(write_end, message, __message_len)
    check(t_written, ret0, 15)
    os.close(write_end)

    os.read(read_end, received, 32)
    check(t_received, ret0, 15)
    os.close(read_end)

    os.write(1, received, 15)
}

fn main() {
    os.pipe(ends)
    check(t_pipe, ret0, 0)

    // The descriptors are 4 bytes wide, so they are loaded explicitly.
    mov edi, [ends]
    mov esi, [ends + 4]
    call transfer

    // uname has number 63.
    ret0 = 63
    r0 = system
    syscall
    check(t_uname, ret0, 0)
    os.write(1, system, 5)
    os.write(1, newline, 1)

    os.exit(0)
}
