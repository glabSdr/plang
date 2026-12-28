// Pointers to structs: several arguments of one type, typed locals and `Self`.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_wider: str = "wider:"
let t_sum: str = "sum:"
let t_named: str = "named:"

struct Size {
    width: i64
    height: i64
}

impl Size {
    fn new(width: i64, height: i64) {
        Self {
            width: width
            height: height
        }
    }

    // `Self` is the struct of the `impl` block. Returns a pointer to the wider one.
    fn wider(other: &Self) {
        ret0 = other.width
        if self.width > ret0 {
            return self
        }
        return other
    }

    // An argument may have the name of a field.
    fn grow(width: i64, other: &Self) {
        self.width += width
        self.height = other.height
    }
}

let small: Size = Size.new(2, 10)
let large: Size = Size.new(5, 20)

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

// Two pointers to the same struct.
fn sum(a: &Size, b: &Size) {
    ret0 = a.width + b.width
    ret0 += a.height
    ret0 += b.height
}

fn main() {
    // With a struct as its type, a local holds a pointer.
    let found: Size = small.wider(large)
    ret0 = found.width
    check(t_wider, ret0, 5)

    small.grow(4, large)
    sum(small, large)
    check(t_sum, ret0, 51)

    // The local `width` does not hide the field.
    let width = 1
    width += [small.width]
    check(t_named, width, 7)
    os.exit(0)
}
