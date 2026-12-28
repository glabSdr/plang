// A line of stars.

define LINE_MAX 16

struct Line {
    length: i64
    stars: [u8; LINE_MAX]
}

impl Line {
    fn new(length: i64) {
        Self {
            length: length
            stars: ['*'; LINE_MAX]
        }
        self.finish()
    }

    // Put a line break after the last star.
    fn finish() {
        let end = self.length
        self.stars[end] = 10
    }

    fn extend(count: i64) {
        let end = self.length
        self.stars[end] = '*'
        self.length += count
        self.finish()
    }

    fn show() {
        let text = self + 8         // `stars` follows the 8 bytes of `length`
        let count = self.length
        count++
        os.write(1, text, count)
    }
}
