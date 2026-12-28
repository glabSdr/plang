// Local instances: `Name.new(args)` inside functions.
//
// The constructor runs every time the declaration is reached. The memory is static:
// an instance exists once and is filled again by the next run.

use "line.p"

let numbers: str = "0123456789"
let colon: str = ": "

struct Tally {
    lines: i64
}

impl Tally {
    // `line` is a pointer to an instance of a struct from another file.
    fn print(line: &Line) {
        line.show()
        self.lines += 1
    }

    fn total() {
        return self.lines
    }
}

let tally: Tally

// A new `row` for every number from `n` to `last`. The arguments of the function keep
// their values across the calls, locals do not.
fn print_rows(n: i64, last: i64) {
    loop {
        let digit = n + numbers
        os.write(1, digit, 1)
        os.write(1, colon, 2)
        let row: Line = Line.new(n)
        tally.print(row)
        if n == last {
            break
        }
        n++
    }
}

fn main() {
    let title: str = "6 stars: "
    os.write(1, title, 9)
    let size = 2
    let first = Line.new(size)
    first.extend(4)
    first.show()

    print_rows(1, 3)
    let code = tally.total()
    os.exit(code)
}
