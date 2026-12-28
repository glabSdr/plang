// Modules: `use` merges other `.p` files into the program.
//
// `numbers.p` also uses `text.p`; the file is still included only once.

use "text.p"
use "numbers.p"

let title: str = "squares:"

fn main() {
    print(title)
    print_squares(1, SQUARES)
    print(newline)
    os.exit(0)
}
