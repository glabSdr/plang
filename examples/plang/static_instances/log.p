// A log with its own static instance. Other files use the instance and its methods.

struct Log {
    prefix: &str
    prefix_len: u64
    entries: i64
}

impl Log {
    fn new(prefix: &str) {
        let count = prefix.len()
        Self {
            prefix: prefix
            prefix_len: count
            entries: 0
        }
    }

    // Print the prefix and the text.
    fn write(text: &str) {
        let start = self.prefix
        let start_len = self.prefix_len
        os.write(1, start, start_len)
        let count = text.len()
        os.write(1, text, count)
        os.write(1, newline, 1)
        self.entries += 1
    }

    fn count() {
        return self.entries
    }
}

let newline: str = "\n"
let log: Log = Log.new(&"[log] ")
