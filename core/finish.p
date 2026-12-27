
fn finish () {
    os.exit(0)
}

fn panic (msg: &str) {
    println(msg)
    os.exit(1)
}