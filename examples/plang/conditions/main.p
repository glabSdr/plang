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

fn main() {
    describe(-5)
    describe(0)
    describe(9)
    describe(10)
    compare(10, 0)      // edge
    compare(5, 4)       // inside, close, nonzero
    os.exit(0)
}
