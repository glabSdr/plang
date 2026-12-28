// Constructor: static instances created with `Name.new(args)`.
//
// The memory of an instance is reserved in the data segment. `new` runs before the
// first statement of `main` and gets the address of the instance as `self`.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_area: str = "area:"
let t_narrow: str = "narrow fields:"
let t_cells: str = "cells:"
let t_untouched: str = "not listed:"
let t_method: str = "method:"

struct Config {
    title: &str
    title_len: u64
    kind: u8
    level: u16
    width: i64
    height: i64
    area: i64
    cells: [i64; 4]
    unused: i64
}

impl Config {
    fn new(title: &str, width: i64, height: i64) {
        // Any statements may stand before the literal.
        let count = title.len()
        if height == 0 {
            height += 7
        }
        Self {
            title: title
            title_len: count
            kind: 'c'
            level: width + 1
            width: width
            height: height
            area: width * height
            cells: [height; 4]
        }
    }

    fn print_title() {
        let text = self.title
        let count = self.title_len
        os.write(1, text, count)
    }

    fn resize(w: i64) {
        self.width = w
        ret0 = w * self.height
        self.area = ret0
        return self.area
    }
}

let first: Config = Config.new(&"first, 6 x 7\n", 6, 0)
let second: Config = Config.new(&"second, 2 x 3\n", 2, 3)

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

fn main() {
    first.print_title()
    second.print_title()

    check(t_area, [first.area], 42)
    movzx ret0, byte [first.kind]
    movzx ret1, word [first.level]
    ret0 += ret1
    check(t_narrow, ret0, 106)
    check(t_cells, [second.cells + 24], 3)
    check(t_untouched, [second.unused], 0)

    let area = second.resize(10)
    check(t_method, area, 30)
    os.exit(0)
}
