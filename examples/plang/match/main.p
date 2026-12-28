// `match`: block arms, single-line arms, a constant as a pattern and a default arm.

define MANY 100

let one: str = "one\n"
let two: str = "two\n"
let many: str = "many\n"
let other: str = "other\n"

// Print a zero-terminated string.
fn print(text: &str) {
    let count = text.len()
    os.write(1, text, count)
}

fn print_two() {
    print(two)
}

fn describe(n: i64) {
    match n {
        1 => {
            print(one)
        }
        2 => print_two()
        MANY => {
            print(many)
        }
        _ => {
            print(other)
        }
    }
}

fn main() {
    describe(1)
    describe(2)
    describe(100)
    describe(7)
    os.exit(0)
}
