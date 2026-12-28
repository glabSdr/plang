// Conditions: `if`, `else if`, `else`, `||`, `&&`, arithmetic and truth tests.

let negative: str = "negative\n"
let zero: str = "zero\n"
let small: str = "small\n"
let large: str = "large\n"
let edge: str = "edge\n"
let inside: str = "inside\n"
let close: str = "close\n"
let nonzero: str = "nonzero\n"

// Print a zero-terminated string.
fn print(text: &str) {
    let count = text.len()
    os.write(1, text, count)
}

fn describe(n: i64) {
    if n < 0 {
        print(negative)
    } else if n == 0 {
        print(zero)
    } else if n <= 9 {
        print(small)
    } else {
        print(large)
    }
}

fn compare(a: i64, b: i64) {
    if a == 0 || a == 10 {
        print(edge)
    }
    if a > 0 && a < 10 {
        print(inside)
    }
    // Arithmetic is allowed on the left side.
    if a - b < 3 {
        print(close)
    }
    // A single value is true if it is not zero.
    if b {
        print(nonzero)
    }
}

struct Limits {
    low: i64
    high: i64
}

let limits: Limits

// Fields can be compared with constants, values and other fields.
fn check_limits(l: &Limits, n: i64) {
    if l.low != 3 || l.low >= l.high {
        print(edge)
    }
    if n > l.low && n < l.high {
        print(inside)
    }
}

fn main() {
    [limits.low] = 3
    [limits.high] = 8
    check_limits(limits, 5)     // inside
    describe(-5)
    describe(0)
    describe(9)
    describe(10)
    compare(10, 0)      // edge
    compare(5, 4)       // inside, close, nonzero
    os.exit(0)
}
