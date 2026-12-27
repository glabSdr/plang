<p align="center">
  <img src="https://img.shields.io/badge/platform-linux%20x86__64-blue?style=flat-square" alt="Platform">
  <img src="https://img.shields.io/badge/target-fasmg-orange?style=flat-square" alt="Target">
  <img src="https://img.shields.io/badge/license-MIT-green?style=flat-square" alt="License">
</p>

# plang

A modern language that transpiles to [fasmg](https://flatassembler.net/docs.php?article=fasmg)-compatible x86-64 assembly.
Clean syntax. Full control. Zero overhead.

**[Website](https://punkolink.com/plang)** &nbsp;|&nbsp; **[Documentation](https://punkolink.com/plang/docs)**

```rust
use 'core'

fn main() {
    let msg: str = "Hello, Plang!"
    println(msg)
    finish()
}
```

```
$ ./plang hello.p
$ fasmg hello.asm hello
$ ./hello
Hello, Plang!
```

## Why Plang

Assembly gives you everything. The experience of writing it takes everything from you.

Plang sits in the gap: you write in a readable, structured language — `fn`, `let`, `struct`, `for`, `match` — and get the exact assembly you'd write by hand. No runtime, no garbage collector, no hidden allocations. The transpiler translates your `.p` files into `.asm` and gets out of the way.

## Features

**Language**
- Functions with typed parameters, return values, and register-mapped arguments
- Structs with field access, initialization, and methods via `impl` blocks
- `let` bindings with type inference for `str`, `u64`, `i64`, `u8`, `[u8; N]`
- Control flow: `if`/`else if`/`else`, `loop`, `for x in a..b`, `match` with pattern matching
- Inline expressions: `++`, `--`, `+=`, `-=`, arithmetic, `||`/`&&` in conditions
- Direct register access when you need it — `r0` through `r15`, named or raw
- Pointers with `&` and dereferencing
- Module system: `use "file.p"` recursively transpiles and merges `.p` files
- Compile-time constants with `define`

**Standard Libraries (4 levels of abstraction)**

| Level | Library | Description |
|-------|---------|-------------|
| 1 | **Lang** | The language itself — registers, structs, control flow, syscalls |
| 2 | **Core** | Memory buffers, print, string ops, number conversion |
| 3 | **Collection** | Vec, DynStr, HashMap, Queue, Stack |
| 4 | **Std** | File I/O, networking, environment, formatting |

Each `.p` file in a project chooses its own abstraction level. A hot loop in bare `lang`, application logic in `std` — freely mixed.

## Installation

**Prerequisites:**
- [fasmg](https://flatassembler.net/download.php) — flat assembler g
- Cargo — for building the transpiler
- Linux x86-64

```bash
git clone https://github.com/glabSdr/plang.git
cd plang
cargo build --release
```

The binary is at `target/release/plang`.

Make sure fasmg's include files are accessible:
```
plang/include/format.inc
```

## Usage

```bash
# Transpile
./plang hello.p

# Assemble
fasmg hello.asm hello

# Run
chmod +x hello
./hello
```

## Examples

### FizzBuzz

```rust
use 'format.inc'

let fizz: str = "Fizz\n"
let buzz: str = "Buzz\n"
let fizzbuzz: str = "FizzBuzz\n"
let tick: str = ".\n"

fn fizzbuzz_check(n: i64) {
    ret0 = n % 15
    if ret0 == 0 {
        os.write(1, &fizzbuzz, 9)
    } else {
        ret0 = n % 3
        if ret0 == 0 {
            os.write(1, &fizz, 5)
        } else {
            ret0 = n % 5
            if ret0 == 0 {
                os.write(1, &buzz, 5)
            }
        }
    }
}

fn main() {
    for i in 1..=20 {
        fizzbuzz_check(i)
    }
    os.exit(0)
}
```

### Structs with Methods

```rust
use 'format.inc'

struct Counter {
    value: i64,
    step: i64
}

impl Counter {
    fn tick(self) {
        self.value += self.step
    }

    fn reset(self) {
        self.value = 0
    }
}

fn main() {
    let c: Counter { value: 0, step: 1 }

    for i in 0..10 {
        c.tick()
    }

    // c.value == 10
    os.exit(0)
}
```

### Multi-file Project

```rust
// membox.p
struct Membox {
    data: [u8; 4096],
    len: u64
}

impl Membox {
    fn push(self, byte: u8) {
        self.data[self.len] = byte
        self.len++
    }
}
```

```rust
// main.p
use 'format.inc'
use "membox.p"

fn main() {
    let buf: Membox { len: 0 }
    buf.push(72)   // 'H'
    buf.push(105)  // 'i'
    os.write(1, &buf.data, buf.len)
    os.exit(0)
}
```

## How It Works

```
  .p file          .asm file         executable
┌──────────┐     ┌──────────┐     ┌──────────┐
│  Plang   │────▶│  fasmg   │────▶│  ELF64   │
│  source  │     │ assembly │     │  binary   │
└──────────┘     └──────────┘     └──────────┘
   plang            fasmg
```

The transpiler parses `.p` source, performs register allocation (renaming `r0`–`r15` to physical x86-64 registers), resolves struct layouts, expands control flow to labels/jumps, and emits clean fasmg assembly. The output is human-readable — you can inspect, modify, and learn from it.

**Register mapping:**

| Plang | x86-64 | Role |
|-------|--------|------|
| `r0` | `rdi` | 1st argument / 1st syscall arg |
| `r1` | `rsi` | 2nd argument |
| `r2` | `rdx` | 3rd argument |
| `r3` | `rcx` | 4th argument |
| `ret0` | `rax` | Return value / syscall number |

## Documentation

Full documentation is available at **[punkolink.com/plang/docs](https://punkolink.com/plang/docs)**, covering all four abstraction levels, the module system, FFI interop, and more.

## Project Structure

```
plang/
├── src/
│   └── main.rs          # Transpiler source
├── include/
│   └── format.inc       # fasmg format/entry boilerplate
├── examples/
│   └── core_lib/        # Multi-file example project
├── Cargo.toml
└── README.md
```

## License

Plang transpiler is licensed under the [MIT License](LICENSE).

This project targets and includes components from [flat assembler g (fasmg)](https://flatassembler.net/) by Tomasz Grysztar, distributed under the BSD 3-Clause License. See [LICENSE](LICENSE) for details.