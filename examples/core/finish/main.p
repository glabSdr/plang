// core/finish.p: the end of the program.
//
// Reads up to 16 bytes. Without input, or if the input begins with `!`, it fails.

use "plang/core/print.p"
use "plang/core/finish.p"

let no_input: str = "no input"
let accepted: str = "accepted"
let input: [u8; 16]

fn main() {
    os.read(0, input, 16)
    if ret0 <= 0 {
        // A string by name: the function of the library, writes to stdout.
        panic(no_input)
    }

    movzx ret0, byte [input]
    if ret0 == '!' {
        // Text in quotes: the statement of the language, writes to stderr.
        panic("forbidden input")
    }

    println(accepted)
    // Exit code 0.
    finish()
}
