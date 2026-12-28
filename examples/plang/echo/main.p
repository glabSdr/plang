// Input: copy standard input to standard output, one buffer at a time.

let buffer: [u8; 8]

fn main() {
    loop {
        os.read(0, buffer, 8)
        // Zero means the end of the input, a negative value is an error.
        if ret0 <= 0 {
            break
        }
        let count = ret0
        os.write(1, buffer, count)
    }
    os.exit(0)
}
