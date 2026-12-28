// Functions: six arguments, one and two return values, recursion.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_six: str = "six:"
let t_quotient: str = "quotient:"
let t_remainder: str = "remainder:"
let t_larger: str = "larger:"
let t_factorial: str = "factorial:"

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

fn sum_six(a: i64, b: i64, c: i64, d: i64, e: i64, g: i64) {
    ret0 = a + b
    ret0 += c
    ret0 += d
    ret0 += e
    ret0 += g
}

// Two results: the quotient in `ret0`, the remainder in `ret1`.
fn divide(a: i64, b: i64) {
    let quotient = a / b
    let remainder = a % b
    return quotient, remainder
}

fn larger(a: i64, b: i64) {
    if a > b {
        return a
    }
    return b
}

// Named arguments keep their values across calls, so recursion is safe.
fn factorial(n: i64) {
    if n <= 1 {
        return 1
    }
    ret0 = n - 1
    factorial(ret0)
    ret0 *= n
}

fn main() {
    sum_six(1, 2, 3, 4, 5, 6)
    check(t_six, ret0, 21)

    divide(17, 5)
    push ret1                   // save the second result across the call
    check(t_quotient, ret0, 3)
    pop ret1
    check(t_remainder, ret1, 2)

    larger(4, 9)
    check(t_larger, ret0, 9)

    factorial(10)
    check(t_factorial, ret0, 3628800)
    os.exit(0)
}
