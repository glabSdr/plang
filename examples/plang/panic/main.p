// `panic`: print a message to stderr and exit with code 1.

let before: str = "before\n"
let after: str = "after\n"

fn require_positive(n: i64) {
    if n <= 0 {
        panic("number must be positive")
    }
}

fn main() {
    require_positive(5)
    os.write(1, before, __before_len)
    require_positive(0)
    os.write(1, after, __after_len)
    os.exit(0)
}
