// Strings: escape sequences, local strings and the length of an argument.

let table: str = "a\tb\n"
let slash: str = "back\\slash\n"
let comment: str = "// not a comment\n"

// Print a zero-terminated string.
fn print(text: &str) {
    let count = text.len()
    os.write(1, text, count)
}

fn main() {
    print(table)
    print(slash)
    print(comment)

    // The text of a local string is stored in the data segment as well.
    let inner: str = "local\n"
    print(inner)

    os.exit(0)
}
