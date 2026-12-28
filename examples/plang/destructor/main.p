// Destructor: `destroy` holds the final logic of a struct.
//
// When `destroy` returns, the memory of the instance is filled with zeros. After the
// call, the name of the instance cannot be used in the same block any more.

let ok: str = " ok\n"
let wrong: str = " WRONG\n"
let t_total: str = "total:"
let t_cleared: str = "cleared:"
let t_early: str = "early return:"
let hello: str = "hello, "
let world: str = "world"
let ending: str = "!\n"

// Collects text and writes it with one system call.
struct Writer {
    fd: i64
    used: i64
    data: [u8; 64]
}

impl Writer {
    fn new(fd: i64) {
        Self {
            fd: fd
            used: 0
        }
    }

    fn put(text: &str) {
        let count = text.len()
        for i in 0..count {
            let to = self.used
            self.data[to] = byte [text]
            self.used += 1
            text++
        }
    }

    // Append the last text and write everything. Returns the number of bytes.
    fn destroy(last: &str) {
        ret0 = self.used
        if ret0 == 0 {
            return 0
        }
        self.put(last)
        let start = self + 16       // `data` follows two fields of 8 bytes
        let count = self.used
        let target = self.fd
        os.write(target, start, count)
        return ret0
    }
}

let output: Writer = Writer.new(1)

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

// The sum of the fields of a destroyed writer is 0.
fn sum_fields(w: &Writer) {
    ret0 = w.fd
    ret0 += w.used
}

fn check_cleared() {
    sum_fields(output)
    check(t_cleared, ret0, 0)
}

fn print_words(n: i64) {
    loop {
        // The same memory is used for every pass.
        let words: Writer = Writer.new(1)
        words.put(world)
        words.destroy(ending)
        n--
        if n == 0 {
            break
        }
    }
}

fn main() {
    output.put(hello)
    output.put(world)
    let total = output.destroy(ending)
    check(t_total, total, 14)
    check_cleared()

    print_words(2)

    let empty = Writer.new(1)
    empty.destroy(ending)
    check(t_early, ret0, 0)
    os.exit(0)
}
