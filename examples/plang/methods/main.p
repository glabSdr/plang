// Methods: `impl`, access to fields through `self`, calls between methods.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_ticks: str = "ticks:"
let t_added: str = "added:"
let t_argument: str = "argument:"
let t_value: str = "value:"

struct Counter {
    value: i64
    step: i64
}

impl Counter {
    // `self` is implicit and is not listed as an argument.
    fn setup(first: i64, by: i64) {
        self.value = first
        self.step = by
    }

    fn tick() {
        ret0 = self.step
        self.value += ret0
    }

    // Both forms call a method of the same object.
    fn tick_twice() {
        tick()
        self.tick()
    }

    fn raise(n: i64) {
        self.value += n
        return self.value
    }

    fn get() {
        return self.value
    }
}

let counter: Counter

// Methods can also be called on an argument of type `&Counter`.
fn raise_by_two(c: &Counter) {
    c.raise(2)
}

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

fn main() {
    counter.setup(10, 5)
    counter.tick()
    counter.tick_twice()
    counter.get()
    check(t_ticks, ret0, 25)

    // The result of a method can be stored directly.
    let result = counter.raise(100)
    check(t_added, result, 125)

    raise_by_two(counter)
    check(t_argument, ret0, 127)

    ret0 = [counter.value]
    check(t_value, ret0, 127)
    os.exit(0)
}
