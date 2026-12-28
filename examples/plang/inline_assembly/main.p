// Inline assembly: any fasm2 instruction can be used next to plang code.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_bits: str = "bits:"
let t_smaller: str = "smaller:"
let t_quotient: str = "quotient:"
let t_vector: str = "vector:"

let left: [i64; 2] = [30; 2]
let right: [i64; 2] = [12; 2]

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

// Names of arguments and plang registers work inside instructions.
fn count_bits(n: i64) {
    popcnt ret0, n
}

fn smaller(a: i64, b: i64) {
    mov ret0, a
    cmp a, b
    cmovg ret0, b
}

// Signed division: `cqo` extends the sign, which `/` does not do.
fn divide_signed(a: i64, b: i64) {
    mov rax, a
    cqo
    idiv b
}

// SSE2: add two pairs of numbers, then both halves of the result.
fn add_vectors() {
    movdqu xmm0, xword [left]
    movdqu xmm1, xword [right]
    paddq xmm0, xmm1
    movhlps xmm1, xmm0
    paddq xmm0, xmm1
    movq rax, xmm0
}

fn main() {
    count_bits(255)
    check(t_bits, ret0, 8)
    smaller(9, 4)
    check(t_smaller, ret0, 4)
    divide_signed(-7, 2)
    check(t_quotient, ret0, -3)
    add_vectors()
    check(t_vector, ret0, 84)
    os.exit(0)
}
