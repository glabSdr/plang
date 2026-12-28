# Plang TODO

Known defects of the transpiler and planned features. The IDs `D1`–`D24` match section 16 of the part "Transpilation" in [standard.draft.md](standard.draft.md), where each one is described with a workaround.

**When an item is done:** add or extend an example in `examples/plang/`, remove the entry from section 16, update the affected section of the standard, and check the item off here.

## 1. Wrong results without an error

The program can assemble and run, but does the wrong thing. Highest priority.

- [ ] **D18** Explicit `self` in a method, `fn m(self, n: i64)`, shifts all arguments by one. The README uses this form. *Suggested: accept and skip `self`.*
- [ ] **D3** `arg = value` and `rcx = value` are emitted as they are, and fasm2 redefines the register name for the whole program. *Expected: `mov`.*
- [ ] **D14** Fields and elements narrower than 8 bytes are written and read as 8 bytes, which damages the data after them. *Expected: access by the size of the field type.*
- [x] **D22** A local or argument with the name of a field replaces the field in `self.x`, `p.x` and `[p.x]`.
- [ ] **D8** `c = a - c` overwrites the right operand first and gives 0.
- [ ] **D9** `/` and `%` give wrong results for a negative dividend: `rdx` is cleared. *Expected: `cqo`.*
- [ ] **D13** `os.exit(ret0)`: the call number overwrites `rax` before the argument is read. *Expected: load `rax` last.*
- [ ] **D21** `g(r1, r0)` and `return ret1, ret0`: the first move overwrites the source of the second. *Expected: `xchg` or a temporary register.*
- [ ] **D6** `let n = s.len()` for a data label also counts the data after the string. *Expected: use `__s_len`.*
- [ ] **D15** A zero byte is inserted after `u8` fields of global literals, so later offsets are wrong.
- [x] **D20** `&"text"` in `new()`: solved by compiling `new` to a function.
- [x] **D24** Names were replaced inside quotes: `'b'` becomes `'rbp'` if there is an argument `b`.
- [ ] `u64` values are compared as signed, so values from 2^63 up count as negative. *Expected: `jb`, `ja`, `jbe`, `jae` for unsigned types. Types of locals must be tracked for this.*
- [ ] Unsigned `/` and `%` also use `idiv`. *Expected: `div` for unsigned types.*
- [ ] Locals (`r8`–`r11`) are not preserved across function calls. *Decide: save them automatically or keep this as a rule.*
- [ ] A second `let` with the same name in one function is ignored; the first one stays in effect. *Expected: an error or real shadowing.*
- [x] Struct fields of an unknown type, such as another struct, were silently dropped. They now stop the assembler with a message.
- [ ] A global `let x: i64` without a value is silently dropped. *Expected: reserve the space (`rq 1`).*
- [ ] Arguments after the sixth are silently ignored in definitions and calls.

## 2. Valid-looking code rejected by the assembler

- [ ] **D5** At most 4 locals per function; the fifth only produces a `; TODO` comment. *Expected: variables on the stack.*
- [ ] **D12** The result of a function cannot be used as a value: `ret0 = f(x)`, `let v = f(x)`.
- [ ] **D11** `match` arms: nested `if`, `loop`, `for` and `match` close the arm too early. Single-line arms do not support assignments, `++`, `return`, `break`, `os.*` or calls with arguments.
- [ ] **D15** The result of a global literal has no label of its own, so methods and passing by address do not work.
- [x] **D16** A struct field in a condition: `if self.x > 1`.
- [ ] **D14** Reading an element of a byte array or a narrow field into a register. *Expected: `movzx` or `movsx`.*
- [ ] **D10** Only one `||` or `&&` per condition, and no `&&` in `else if`.
- [ ] **D23** A comment on the same line as a compound assignment, `++`, `--` or `panic("…")`.
- [ ] **D4** Expressions in `return a + b` and `ret0 += b + 1`.
- [x] **D19** `self.method()` and `argument.method()`.
- [x] **D17** Two struct pointer arguments with a field name in common.
- [ ] **D7** `field++` and `[a]++`: the operand size is missing.
- [ ] **D2** A `define` name as the array length in `let`. Without a value, the declaration even disappears without an error.
- [ ] **D1** A single quote inside a string: `"it's"`.
- [ ] Arithmetic on the right side of a condition: `if a > b + 1`.
- [ ] A shift by a variable: `a << b`. *Expected: go through `cl`.*
- [ ] String literals as arguments: `print("text")`.
- [ ] A label without a leading dot inside a function hides the generated local labels.

## 3. Missing language features

### 3.1 Deleting a variable or a struct instance

- [x] **Structs:** `object.destroy(args)` runs the final logic, fills the memory with zeros and removes the name until the end of the block. See section 13.4 of the standard.
- [ ] **Variables:** not designed in detail, see below.

Today a local value declared with `let` exists until the end of the function, and its register is never released. Together with D5 this limits a function to 4 locals in total, not 4 at a time.

Proposed syntax (`drop` is a working name):

```rust
let a = 5
...
drop a          // a no longer exists, its register is free
let b = 6       // may use the same register
```

| Target | Proposed effect |
|---|---|
| Local value | the register is released and the name removed; no instruction is emitted |
| Local string or array | the pointer register is released; the data stays in the data segment |
| Argument, global value | not allowed at first |

- [ ] Agree on the keyword and the rules above.
- [ ] Replace the counter `local_var_count` with a set of free registers (`allocate_local` in `plang/src/transpiler/mod.rs`).
- [ ] Remove the name from `current_local_map`.
- [ ] Report an error when a deleted name is used, deleted twice or was never declared. The check for structs is in `plang/src/transpiler/destructors.rs`.
- [ ] Forbid deleting the counter of a running `for`.
- [ ] Add the example `drop_variable` (more than 4 locals in sequence).
- [ ] Describe it in the standard and add it to the grammar and the reserved words.

Open questions:

1. **Should names be deleted, and `destroy` be called, automatically at the end of a block?** That would add block scopes and make most explicit deletions unnecessary.
2. **Should the memory of a destroyed struct be reused?** Instances are static, so it stays reserved. Real release needs instances in `Membox` or on the stack.

### 3.2 Other features

- [ ] `while`
- [ ] Taking both results of a call: `ret0, ret1 = f(x)`. Until then: `f(x)`, then `ret0` and `ret1`
- [ ] `/=`, `%=`, `<<=`, `>>=`
- [ ] `!x` and parentheses in conditions; expressions with several operators
- [x] `new` with arguments for global instances: `let p: Point = Point.new(1, 2)`
- [x] `Name.new(args)` inside functions. The memory is static, so recursive calls share one instance; separate instances need the stack (D5) or `Membox`.
- [x] Methods of a struct from another file: `object.method()`
- [ ] One-line struct literals: `let c: Counter { value: 0, step: 1 }` (shown in the README)
- [ ] Nested structs
- [ ] Indexing of arrays outside structs: `buf[i]`
- [ ] Ranges and alternatives in `match` patterns
- [ ] `pub use`
- [ ] `else` on its own line after `}`
- [ ] Block scopes
- [ ] More than 6 arguments
- [ ] Passing `&str` as a pointer and a length: started in `plang/src/lowering/fat_pointers.rs`, not connected
- [ ] Command line arguments and environment in `main`

## 4. Diagnostics

- [ ] Unknown statements are passed to fasm2 without a warning. Errors then refer to lines of the `.asm` file, not of the `.p` file. *Expected: messages with the file and line of the source.*
- [ ] The transpiler returns code 0 even if a `.p` file from `use` is missing or a struct field stays unresolved.
- [ ] `break` and `continue` outside a loop only produce a comment in the output.
- [ ] Reserved names (`add`, `local`, `str`, …) are not checked.
- [ ] Debug output (`[inject]`, `[final_pass]`) is always printed to stderr. *Expected: only with a flag.*

## 5. Libraries

Checked by using each file from a small program.

- [x] `core/dynamic_space.p` assembles, and `new` and `alloc` work. The program has to define `DynamicSpaceMaxNumber`.
- [x] `core/dynamic_space.p`: `alloc` fills `sizes`; `free` releases the block in `membox` and corrects the addresses in `map`.
- [x] `core/dynamic_space.p`: `alloc` checks the limit `DynamicSpaceMaxNumber` and uses the lowest free index, also of freed blocks.
- [x] `core/table_core.p` works: `new`, `get_row_start`, `sized_copy`, `resize`. See `examples/core/table_core`.
- [x] `core/table_core.p`: `destroy` frees the block. A second `destroy` and `resize` of a destroyed table end with `panic`.
- [ ] `core/dynamic_space.p`: only one `DynamicSpace` per program is possible, because all of them share `membox`. *Suggested: a pointer to a `Membox` as a field.*
- [ ] `core/dynamic_space.p`: the field `length` is not used.
- [ ] `core/finish.p`: `panic(name)` writes to stdout, but `panic("text")` of the language to stderr.
- [ ] `core/table_core.p`: the number of bytes per cell is always 1.
- [x] `core/membox.p`: `Membox.new()` sets `length` to 0 and `size` to `MEMBOX_SIZE`; it used the type name `u64` as a value.
- [x] `core/membox.p`: `free` lost the first byte after the freed block and crashed on the last block. It now also refuses blocks beyond the allocated data.
- [x] `core/membox.p`: `alloc` and `free` pass their arguments to the checks.
- [ ] `core/membox.p`: `free` moves the data after the block, so addresses returned by earlier `alloc` calls become wrong. Use `DynamicSpace.free`, which corrects its `map`.
- [x] `core/print.p` and `core/finish.p` work, see `examples/core`.
- [ ] `collection/` and `std/` contain only empty files.

## 6. Code, documentation and repository

- [ ] README: explicit `self`, one-line struct literals, `r2` and `r3`, and `use 'core'` do not work as shown. The project structure and the usage commands (without `fasm2.inc`) are out of date.
- [ ] Unused code: `prescan_struct_defs`, most of `fat_pointers.rs`, the variable `quote_char`.
- [ ] `use 'file.inc'` writes an absolute path into the `.asm` file, so the file works only on the same machine.
- [ ] `examples/core/main.out` is still tracked by git: `git rm --cached examples/core/main.out`.
- [ ] Decide whether the prebuilt binary `plang/plang` belongs in the repository. It must be rebuilt after every change.
- [ ] Run `cargo test` and `examples/plang/test.sh` automatically (CI).

## Suggested order

1. **D18, D3, D8, D9, D13, D21, D23:** small, independent fixes.
2. **D14, D7:** together, as both concern how fields are resolved.
3. **D5 and section 3.1:** together, as both change how locals get their registers.
4. **D11, D12, D10:** needed for most real programs.
5. **`core`**, once the language supports what it uses.
