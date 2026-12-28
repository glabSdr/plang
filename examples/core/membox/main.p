// core/membox.p: one piece of memory that is divided into blocks.
//
// A block is known by its position in `data`. Blocks lie next to each other, so
// freeing one moves everything behind it.

use "plang/core/print.p"
use "plang/core/finish.p"
use "plang/core/membox.p"

define MEMBOX_SIZE 8

let used: str = " used: "
let digits: str = "0123456789"
let box: Membox = Membox.new()

// Fill a block with one letter.
fn fill(start: i64, count: i64, letter: i64) {
    for i in 0..count {
        mov ret0, letter
        mov [box.data + start], al
        start++
    }
}

// Print all bytes, a dot for a zero, and the number of bytes in use.
fn show() {
    for i in 0..MEMBOX_SIZE {
        movzx ret0, byte [box.data + i]
        if ret0 == 0 {
            os.write(1, digits_dot, 1)
        } else {
            let at: i64 = box + 16
            at += i
            os.write(1, at, 1)
        }
    }
    print(used)
    let digit: i64 = digits
    digit += [box.length]
    os.write(1, digit, 1)
    print(new_line)
}

let digits_dot: str = "."

fn main() {
    // `alloc` returns the position of the block: 0, 2 and 5.
    box.alloc(2)
    fill(ret0, 2, 'a')
    box.alloc(3)
    fill(ret0, 3, 'b')
    box.alloc(1)
    fill(ret0, 1, 'c')
    show()

    // Copy the first two bytes over the last two of the second block.
    box.copy(3, 0, 2)
    show()

    // Free the first block. The others now begin at 0 and 3.
    box.free(0, 2)
    show()

    // 4 bytes are used, so there is no space for 5 more.
    box.alloc(5)
    finish()
}
