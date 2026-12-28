// FizzBuzz: functions, loops, conditions and number output together.

let fizz: str = "Fizz"
let buzz: str = "Buzz"
let newline: str = "\n"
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

fn print_line(n: i64) {
    let by_three = n % 3
    let by_five = n % 5
    if by_three == 0 {
        os.write(1, fizz, 4)
    }
    if by_five == 0 {
        os.write(1, buzz, 4)
    }
    if by_three != 0 && by_five != 0 {
        print_number(n)
    }
    os.write(1, newline, 1)
}

// The counter is an argument, because `for` counters do not survive calls.
fn run(n: i64, last: i64) {
    loop {
        print_line(n)
        if n == last {
            break
        }
        n++
    }
}

fn main() {
    run(1, 15)
    os.exit(0)
}
