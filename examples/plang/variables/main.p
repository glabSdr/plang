// Variables: global data, constants, untyped `let` and local registers.

define LIMIT 40

let ok: str = "sum is 57\n"
let wrong: str = "sum is wrong\n"

let small: u16 = 2
let count: i64 = 5
let total = 7
// Data lines may also be written without `let`.
extra i64 3

fn main() {
    // 40 + 5 + 7 + 3
    let sum: i64 = LIMIT
    let part = [count]
    sum += part
    sum += [total]
    sum += [extra]

    // Data narrower than 8 bytes is loaded with an explicit instruction.
    movzx ret0, word [small]
    sum += ret0

    if sum == 57 {
        os.write(1, ok, __ok_len)
    } else {
        os.write(1, wrong, __wrong_len)
    }
    os.exit(sum)
}
