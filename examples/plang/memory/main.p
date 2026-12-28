// Memory: arrays, pointers, sizes and copying.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_total: str = "total:"
let t_last: str = "last:"
let t_ones: str = "ones:"

let numbers: [i64; 5]
let ones: [i64; 3] = [1; 3]
let source: str = "copied text\n"
let target: [u8; 16]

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

// Write 0, 10, 20, ... to `count` numbers starting at `p`.
fn fill(p: i64, count: i64) {
    let value = 0
    for i in 0..count {
        [p] = value
        value += 10
        p += 8
    }
}

fn sum(p: i64, count: i64) {
    ret0 = 0
    for i in 0..count {
        ret0 += [p]
        p += 8
    }
}

// Copy single bytes. The copy goes through `ret0`.
fn copy_bytes(to: i64, source_at: i64, count: i64) {
    for i in 0..count {
        byte [to] = byte [source_at]
        to++
        source_at++
    }
}

fn main() {
    fill(numbers, 5)
    sum(numbers, 5)
    check(t_total, ret0, 100)

    ret0 = [numbers + 32]
    check(t_last, ret0, 40)

    sum(ones, 3)
    check(t_ones, ret0, 3)

    copy_bytes(target, source, __source_len)
    byte [target] = 'C'
    os.write(1, target, __source_len)
    os.exit(0)
}
