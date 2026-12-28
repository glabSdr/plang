// Structs: instances, a literal, access by name and through a pointer.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_area: str = "area:"
let t_grown: str = "grown:"
let t_literal: str = "literal:"

struct Rect {
    width: i64
    height: i64
}

struct Buffer {
    used: i64
    data: [u8; 16]
}

let rect: Rect
let buffer: Buffer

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

fn area(r: &Rect) {
    ret0 = r.width
    ret0 *= r.height
}

fn grow(r: &Rect, by: i64) {
    r.width += by
    r.height += by
}

// Elements of a byte array are written one by one.
fn fill(buf: &Buffer) {
    buf.data[0] = 'a'
    buf.data[1] = 'b'
    buf.data[2] = 10
    buf.used = 3
}

fn show(buf: &Buffer) {
    let text = buf + 8            // `data` follows the 8 bytes of `used`
    let count = buf.used
    os.write(1, text, count)
}

fn main() {
    // Access by name.
    [rect.width] = 3
    [rect.height] = 4
    area(rect)
    check(t_area, ret0, 12)

    grow(&rect, 2)
    area(&rect)
    check(t_grown, ret0, 30)

    let square: Rect {
        width: 7
        height: 7
    }
    area(square)
    check(t_literal, ret0, 49)

    fill(buffer)
    show(buffer)
    os.exit(0)
}
