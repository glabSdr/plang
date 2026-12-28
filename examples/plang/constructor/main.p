// Constructor: `new` describes the initial field values of a struct.

struct Config {
    title: &str
    width: i64
    height: i64
    cells: [i64; 4]
}

impl Config {
    fn new() {
        Self {
            title: &"config"
            width: 6
            height: 7
            cells: [1; 4]
        }
    }
}

let config = Config.new()
let newline: str = "\n"

fn main() {
    os.write(1, [config.title], 6)
    os.write(1, newline, 1)

    // 6 * 7 + the last cell
    let area = [config.width]
    area *= [config.height]
    area += [config.cells + 24]
    os.exit(area)
}
