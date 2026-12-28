// Output of numbers.

use "text.p"

define SQUARES 5

let digits: [u8; 20]

// Print a number that is not negative.
fn print_number(n: i64) {
    let p = digits + 20         // digits are written from the end
    loop {
        p--
        ret0 = n % 10
        ret0 += '0'
        mov [p], al
        ret0 = n / 10
        mov n, ret0
        if n == 0 {
            break
        }
    }
    ret0 = digits + 20
    ret0 -= p
    let count = ret0
    os.write(1, p, count)
}

// Arguments keep their values across calls, so `n` is used as the counter.
fn print_squares(n: i64, last: i64) {
    loop {
        if n > last {
            break
        }
        print(space)
        ret0 = n * n
        print_number(ret0)
        n++
    }
}
