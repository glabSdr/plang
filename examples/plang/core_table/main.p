// The core library: tables of bytes in dynamic memory.
//
// The path is searched for in the parent directories, up to the root of the project.

use "plang/core/print.p"
use "plang/core/finish.p"
use "plang/core/membox.p"
use "plang/core/dynamic_space.p"
use "plang/core/table_core.p"

// Bytes for all blocks together, and the number of blocks.
define MEMBOX_SIZE 64
define DynamicSpaceMaxNumber 3

let line: str = "--"

let letters: TableCore = TableCore.new(3, 2)
let digits: TableCore = TableCore.new(2, 2)

// Fill a table with a sequence of characters.
fn fill(t: &TableCore, letter: i64) {
    let at: i64 = t.get_row_start(0)
    // `data` follows two fields of 8 bytes.
    at += membox
    at += 16
    let count: i64 = t.width
    ret0 = t.height
    count *= ret0
    for i in 0..count {
        mov ret0, letter
        mov [at], al
        at++
        letter++
    }
}

// Print the rows from `row` on. A zero byte is shown as a dot.
fn show(t: &TableCore, row: i64) {
    loop {
        if row >= t.height {
            break
        }
        let from: i64 = t.get_row_start(row)
        from += membox
        from += 16
        let count: i64 = t.width
        show_bytes(from, count)
        row++
    }
    println(line)
}

let dot: str = "."

fn show_bytes(from: i64, count: i64) {
    for i in 0..count {
        movzx ret0, byte [from]
        if ret0 == 0 {
            os.write(1, dot, 1)
        } else {
            os.write(1, from, 1)
        }
        from++
    }
    println(empty)
}

let empty: str = ""

// Every pass creates a table and frees its block again. Without `destroy`, the third
// pass would not find a free block.
fn use_temporary_tables(n: i64) {
    loop {
        let temporary: TableCore = TableCore.new(n, 1)
        fill(temporary, 'A')
        show(temporary, 0)
        temporary.destroy()
        n--
        if n == 0 {
            break
        }
    }
}

fn main() {
    fill(letters, 'a')
    fill(digits, '0')
    show(letters, 0)

    // The block of `letters` is replaced, and the block of `digits` moves in memory.
    letters.resize(5, 3)
    show(letters, 0)
    show(digits, 0)

    letters.resize(2, 1)
    show(letters, 0)

    use_temporary_tables(3)

    // The block of `digits` moves again when `letters` is destroyed.
    letters.destroy()
    show(digits, 0)

    // Rows are checked.
    digits.get_row_start(2)
    finish()
}
