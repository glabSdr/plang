# Plang Language Support for JetBrains IDEs

Syntax highlighting plugin for the Plang assembly language (`.p` files).

## Features

- Syntax highlighting for keywords, types, registers, syscalls, strings, numbers, comments
- File type association for `.p` files
- Line comment support (`//`)
- Brace matching (`{}`, `()`, `[]`)
- Customizable color scheme (Settings → Editor → Color Scheme → Plang)

## Build

Requires JDK 17+ and Gradle.

```bash
./gradlew buildPlugin
```

The built plugin will be at `build/distributions/plang-jetbrains-1.0.0.zip`.

## Install

1. Open your JetBrains IDE (IntelliJ IDEA, CLion, etc.)
2. Go to **Settings → Plugins → ⚙️ → Install Plugin from Disk...**
3. Select the `.zip` file from `build/distributions/`
4. Restart the IDE

## Token Categories

| Category   | Examples                                      |
|------------|-----------------------------------------------|
| Keywords   | `fn`, `let`, `struct`, `use`, `entry`, `end`  |
| Types      | `u8`, `u16`, `u32`, `u64`, `String`, `bool`   |
| Registers  | `r0`-`r5`, `ret0`, `ret1`, `l0`-`l3`          |
| Syscalls   | `os.write`, `os.exit`, `os.read`              |
| Operators  | `->`, `=>`, `::`, `&`                         |
| Directives | `include`, `format`, `section`                |
