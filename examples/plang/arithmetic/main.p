// Arithmetic: every operator, compound assignment, `++` and `--`.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_add: str = "add:"
let t_sub: str = "sub:"
let t_mul: str = "mul:"
let t_div: str = "div:"
let t_rem: str = "rem:"
let t_and: str = "and:"
let t_or: str = "or:"
let t_xor: str = "xor:"
let t_shl: str = "shl:"
let t_shr: str = "shr:"
let t_compound: str = "compound:"
let t_incdec: str = "incdec:"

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

fn operators(a: i64, b: i64) {
    ret0 = a + b
    check(t_add, ret0, 23)
    ret0 = a - b
    check(t_sub, ret0, 17)
    ret0 = a * b
    check(t_mul, ret0, 60)
    ret0 = a / b
    check(t_div, ret0, 6)
    ret0 = a % b
    check(t_rem, ret0, 2)
    ret0 = a & b
    check(t_and, ret0, 0)
    ret0 = a | b
    check(t_or, ret0, 23)
    ret0 = a ^ 5
    check(t_xor, ret0, 17)
    ret0 = a << 2
    check(t_shl, ret0, 80)
    ret0 = a >> 2
    check(t_shr, ret0, 5)
}

fn assignments(a: i64) {
    // 10, 15, 12, 120, 120, 121, 122
    let x = a
    x += 5
    x -= 3
    x *= a
    x &= 127
    x |= 1
    x ^= 3
    check(t_compound, x, 122)

    a++
    a++
    a--
    check(t_incdec, a, 11)
}

fn main() {
    operators(20, 3)
    assignments(10)
    os.exit(0)
}
