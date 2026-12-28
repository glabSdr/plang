# Plang TODO

Known defects of the transpiler and planned features. The IDs `D1`–`D24` match section 16 of the part "Transpilation" in [standard.draft.md](standard.draft.md), where each one is described with a workaround.

**When an item is done:** add or extend an example in `examples/plang/`, remove the entry from section 16, update the affected section of the standard, and check the item off here.

## 1. Wrong results without an error

The program can assemble and run, but does the wrong thing. Highest priority.

- [ ] **D18** Explicit `self` in a method, `fn m(self, n: i64)`, shifts all arguments by one. The README uses this form. *Suggested: accept and skip `self`.*
- [ ] **D3** `arg = value` and `rcx = value` are emitted as they are, and fasm2 redefines the register name for the whole program. *Expected: `mov`.*
- [ ] **D14** Fields and elements narrower than 8 bytes are written and read as 8 bytes, which damages the data after them. *Expected: access by the size of the field type.*
- [ ] **D22** A local or argument with the name of a field replaces the field in `self.x`, `p.x` and `[p.x]`.
- [ ] **D8** `c = a - c` overwrites the right operand first and gives 0.
- [ ] **D9** `/` and `%` give wrong results for a negative dividend: `rdx` is cleared. *Expected: `cqo`.*
- [ ] **D13** `os.exit(ret0)`: the call number overwrites `rax` before the argument is read. *Expected: load `rax` last.*
- [ ] **D21** `g(r1, r0)` and `return ret1, ret0`: the first move overwrites the source of the second. *Expected: `xchg` or a temporary register.*
- [ ] **D6** `let n = s.len()` for a data label also counts the data after the string. *Expected: use `__s_len`.*
- [ ] **D15** A zero byte is inserted after `u8` fields of global literals, so later offsets are wrong.
- [x] **D20** `&"text"` in `new()`: solved by compiling `new` to a function.
- [ ] **D24** Names are replaced inside quotes: `'b'` becomes `'rbp'` if there is an argument `b`.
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
- [ ] **D16** A struct field in a condition: `if self.x > 1`.
- [ ] **D14** Reading an element of a byte array or a narrow field into a register. *Expected: `movzx` or `movsx`.*
- [ ] **D10** Only one `||` or `&&` per condition, and no `&&` in `else if`.
- [ ] **D23** A comment on the same line as a compound assignment, `++`, `--` or `panic("…")`.
- [ ] **D4** Expressions in `return a + b` and `ret0 += b + 1`.
- [x] **D19** `self.method()` and `argument.method()`.
- [ ] **D17** Two struct pointer arguments with a field name in common.
- [ ] **D7** `field++` and `[a]++`: the operand size is missing.
- [ ] **D2** A `define` name as the array length in `let`. Without a value, the declaration even disappears without an error.
- [ ] **D1** A single quote inside a string: `"it's"`.
- [ ] Arithmetic on the right side of a condition: `if a > b + 1`.
- [ ] A shift by a variable: `a << b`. *Expected: go through `cl`.*
- [ ] String literals as arguments: `print("text")`.
- [ ] A label without a leading dot inside a function hides the generated local labels.

## 3. Missing language features

### 3.1 Deleting a variable or a struct instance

**Status: requested, not designed in detail.** Today a name declared with `let` exists until the end of the function, and its register is never released. Together with D5 this limits a function to 4 locals in total, not 4 at a time. Struct instances, arrays and strings stay in the data segment for the whole run.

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
| Struct instance | the name can no longer be used; the memory is handled as decided below |
| Argument, global value | not allowed at first |

- [ ] Agree on the keyword and the rules above.
- [ ] Replace the counter `local_var_count` with a set of free registers (`allocate_local` in `plang/src/transpiler/mod.rs`).
- [ ] Remove the name from `current_local_map`, and from `var_types` for structs.
- [ ] Report an error when a deleted name is used, deleted twice or was never declared.
- [ ] Define deletion inside blocks. *Suggested: only in the block that contains the `let`; otherwise the name would exist or not depending on the path taken.*
- [ ] Forbid deleting the counter of a running `for`.
- [ ] Add the examples `drop_variable` (more than 4 locals in sequence) and `drop_struct`.
- [ ] Describe it in the standard and add it to the grammar and the reserved words.

Open questions:

1. **What happens to the memory of a struct?** Instances are static, so there is nothing to give back to the system. Options: only forget the name; also fill the memory with zeros; or add dynamic instances in `Membox` and free them there. The last one gives real deletion, but needs a working `core` (section 5) and a way to create instances at run time.
2. **Should names be deleted automatically at the end of a block?** That would add block scopes and make most explicit deletions unnecessary.
3. **Should a struct be able to define its own cleanup method**, called on deletion?

### 3.2 Other features

- [ ] `while`
- [ ] `/=`, `%=`, `<<=`, `>>=`
- [ ] `!x` and parentheses in conditions; expressions with several operators
- [x] `new` with arguments for global instances: `let p: Point = Point.new(1, 2)`
- [x] `Name.new(args)` inside functions. The memory is static, so recursive calls share one instance; separate instances need the stack (D5) or `Membox`.
- [x] Methods of a struct from another file: `object.method()`
- [ ] One-line struct literals: `let c: Counter { value: 0, step: 1 }` (shown in the README)
- [ ] Nested structs
- [ ] Indexing of arrays outside structs: `buf[i]`
- [ ] Ranges and alternatives in `match` patterns
- [ ] `pub use` (used in `core/mod.p`)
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
- [ ] `core/dynamic_space.p`: `alloc` does not fill `sizes` and does not check the limit `DynamicSpaceMaxNumber`; the other methods are commented out.
- [ ] `core/table_core.p` does not assemble. It relies on features from sections 2 and 3, and the instance name `ds` is a fasm2 directive.
- [ ] `core/mod.p` does not work, because it consists of `pub use` lines.
- [ ] `core/membox.p` assembles, but `new` sets `length` and `size` to the type name `u64` instead of a value, and the checks `is_it_possible_to_…_or_panic()` are called without their arguments.
- [ ] `core/print.p` and `core/finish.p` work. Add examples for them.
- [ ] `collection/` and `std/` contain only empty files.

## 6. Code, documentation and repository

- [ ] README: explicit `self`, one-line struct literals, `r2` and `r3`, and `use 'core'` do not work as shown. The project structure and the usage commands (without `fasm2.inc`) are out of date.
- [ ] Unused code: `prescan_struct_defs`, most of `fat_pointers.rs`, the variable `quote_char`.
- [ ] `use 'file.inc'` writes an absolute path into the `.asm` file, so the file works only on the same machine.
- [ ] `examples/core/main.out` is still tracked by git: `git rm --cached examples/core/main.out`.
- [ ] Decide whether the prebuilt binary `plang/plang` belongs in the repository. It must be rebuilt after every change.
- [ ] Run `cargo test` and `examples/plang/test.sh` automatically (CI).

## Suggested order

1. **D18, D3, D8, D9, D13, D21, D23, D24:** small, independent fixes.
2. **D14, D22, D16, D7, D17:** together, as they all concern how fields are resolved.
3. **D5 and section 3.1:** together, as both change how locals get their registers.
4. **D11, D12, D10:** needed for most real programs.
5. **`core`**, once the language supports what it uses.
