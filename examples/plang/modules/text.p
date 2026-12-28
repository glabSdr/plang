// Text output shared by the other files.

let newline: str = "\n"
let space: str = " "

// Print a zero-terminated string.
fn print(text: &str) {
    let count = text.len()
    os.write(1, text, count)
}
