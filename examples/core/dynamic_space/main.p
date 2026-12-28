// core/dynamic_space.p: blocks with an index that does not change.
//
// The file creates `membox`, the memory for all blocks. A program must have only one
// DynamicSpace, because `free` corrects the addresses only in its own table.

use "plang/core/print.p"
use "plang/core/finish.p"
use "plang/core/dynamic_space.p"

define MEMBOX_SIZE 32
define DynamicSpaceMaxNumber 3

let blocks: DynamicSpace = DynamicSpace.new()

let red: str = "red"
let green: str = "green"
let blue: str = "blue"
let yellow: str = "yellow"
let digits: str = "0123456789"
let colon: str = ": "
let at_text: str = " at "

// Store a text in a new block and return the index of the block.
fn save(text: &str) {
    let count: i64 = text.len()
    blocks.alloc(count)
    write_text(ret0, text)
}

fn write_text(index: i64, text: &str) {
    blocks.get_or_panic(index)
    let to: i64 = ret0
    let count: i64 = ret1
    for i in 0..count {
        movzx ret0, byte [text]
        mov [membox.data + to], al
        to++
        text++
    }
    return index
}

fn print_digit(n: i64) {
    let digit: i64 = digits + n
    os.write(1, digit, 1)
}

// Print the index, the content and the address of a block.
fn show(index: i64) {
    print_digit(index)
    print(colon)

    // The address is asked for every time and never kept.
    blocks.get_or_panic(index)
    let start: i64 = membox + 16
    start += ret0
    let count: i64 = ret1
    os.write(1, start, count)

    print(at_text)
    blocks.get_or_panic(index)
    print_digit(ret0)
    print(new_line)
}

fn main() {
    save(red)
    save(green)
    save(blue)
    show(0)
    show(1)
    show(2)
    print(new_line)

    // `green` and `blue` move, but keep their indexes.
    blocks.free(0)
    show(1)
    show(2)
    print(new_line)

    // The free index 0 is used again. The block lies behind all others.
    save(yellow)
    show(ret0)

    // All 3 indexes are in use.
    save(red)
    finish()
}
