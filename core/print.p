fn print(msg: &str) {
    let len: u64 = msg.len();
    os.write(1, msg, len)
}

let new_line: str = "\n"

fn println(msg: &str) {
    print(msg);
    print(new_line);
}