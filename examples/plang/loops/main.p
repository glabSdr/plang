// Loops: `for` with both kinds of ranges, `loop`, `break`, `continue`, nesting.

let star: str = "*"
let newline: str = "\n"
let digits: str = "0123456789"

// Nested `for`. Locals survive system calls, but not calls of other functions.
fn triangle(height: i64) {
    for row in 1..=height {
        for column in 0..row {
            os.write(1, star, 1)
        }
        os.write(1, newline, 1)
    }
}

// `continue` skips even numbers, `break` stops after 7.
fn odd_digits() {
    for i in 0..10 {
        ret0 = i & 1
        if ret0 == 0 {
            continue
        }
        let address = i + digits
        os.write(1, address, 1)
        if i == 7 {
            break
        }
    }
    os.write(1, newline, 1)
}

// `loop` runs until `break`.
fn countdown(n: i64) {
    loop {
        let address = n + digits
        os.write(1, address, 1)
        if n == 0 {
            break
        }
        n--
    }
    os.write(1, newline, 1)
}

fn main() {
    triangle(4)
    odd_digits()
    countdown(5)
    os.exit(0)
}
