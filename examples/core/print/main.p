// core/print.p: text output.

use "plang/core/print.p"

let first: str = "print does not end the line, "
let second: str = "println does"
let empty: str = ""
let names: [i64; 2]

fn greet(name: &str) {
    let hello: str = "hello, "
    print(hello)
    println(name)
}

fn main() {
    print(first)
    println(second)

    // An empty line.
    println(empty)

    // A string is passed as an address, so it can also be read from memory.
    let world: str = "world"
    [names] = world
    greet([names])

    // The line break of the library can be used on its own.
    print(new_line)
    os.exit(0)
}
