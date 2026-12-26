use std::env;
use std::fs;
use std::path::Path;
use std::process;

/// Register name mappings (longest-first to avoid prefix collisions).
const REGISTER_MAP: &[(&str, &str)] = &[
    ("ret0", "rax"),
    ("ret1", "rdx"),
    ("r0",   "rdi"),
    ("r1",   "rsi"),
    ("l0",   "r11"),
    ("l1",   "r8"),
    ("l2",   "r9"),
    ("l3",   "r10"),
];

/// Linux x86-64 syscall table: name → syscall number.
const SYSCALL_MAP: &[(&str, u64)] = &[
    ("read",    0),
    ("write",   1),
    ("open",    2),
    ("close",   3),
    ("stat",    4),
    ("fstat",   5),
    ("lstat",   6),
    ("poll",    7),
    ("lseek",   8),
    ("mmap",    9),
    ("mprotect",10),
    ("munmap",  11),
    ("brk",     12),
    ("ioctl",   16),
    ("access",  21),
    ("pipe",    22),
    ("dup",     32),
    ("dup2",    33),
    ("getpid",  39),
    ("fork",    57),
    ("execve",  59),
    ("exit",    60),
    ("wait4",   61),
    ("kill",    62),
    ("fcntl",   72),
    ("getcwd",  79),
    ("chdir",   80),
    ("mkdir",   83),
    ("rmdir",   84),
    ("unlink",  87),
    ("chmod",   90),
    ("chown",   92),
    ("getuid",  102),
    ("getgid",  104),
    ("gettid",  186),
    ("socket",  41),
    ("connect", 42),
    ("accept",  43),
    ("bind",    49),
    ("listen",  50),
    ("clone",   56),
    ("openat",  257),
];

/// Syscall argument registers in order: rdi, rsi, rdx, r10, r8, r9.
/// Expressed as custom register names so they go through the normal pipeline.
const SYSCALL_ARG_REGS: &[&str] = &["r0", "r1", "ret1", "l3", "l1", "l2"];

/// Function argument registers — same convention as syscall args.
/// fn foo(a, b, c, d, e, f) → a=r0(rdi), b=r1(rsi), c=ret1(rdx),
///                              d=l3(r10), e=l1(r8), f=l2(r9)
const FN_ARG_REGS: &[&str] = &["r0", "r1", "ret1", "l3", "l1", "l2"];

/// Local variable registers in allocation order.
/// l1, l2, l3 first; l0 last (may conflict with syscall scratch).
const LOCAL_VAR_REGS: &[&str] = &["l1", "l2", "l3", "l0"];

/// Callee-saved registers used to preserve function arguments across syscalls.
/// These survive both `call` and `syscall` instructions.
const CALLEE_SAVED_REGS: &[&str] = &["rbx", "rbp", "r12", "r13", "r14", "r15"];

/// Map a plang type to a fasmg data directive for struct fields.
/// Returns the directive and the size in bytes.
fn struct_field_directive(ty: &str) -> Option<(&'static str, usize)> {
    match ty {
        "i8"  | "u8"  => Some(("db", 1)),
        "i16" | "u16" => Some(("dw", 2)),
        "i32" | "u32" => Some(("dd", 4)),
        "i64" | "u64" => Some(("dq", 8)),
        "&str"         => Some(("dq", 8)), // pointer
        _ => None,
    }
}

/// Parsed struct field.
#[derive(Clone, Debug)]
struct StructField {
    name: String,
    ty: String,
}

/// Parsed struct definition.
#[derive(Clone, Debug)]
struct StructDef {
    name: String,
    fields: Vec<StructField>,
}

impl StructDef {
    /// Emit fasmg `struc` block.
    fn to_fasm(&self) -> String {
        let mut out = format!("struc {}\n", self.name);
        out.push_str("    label .\n");
        for f in &self.fields {
            if let Some((directive, _)) = struct_field_directive(&f.ty) {
                out.push_str(&format!("    .{} {} ?\n", f.name, directive));
            }
        }
        out.push_str("end struc\n");
        out
    }

    /// Compute byte offset of a field within the struct.
    fn field_offset(&self, field_name: &str) -> Option<usize> {
        let mut offset = 0;
        for f in &self.fields {
            if f.name == field_name {
                return Some(offset);
            }
            if let Some((_, size)) = struct_field_directive(&f.ty) {
                offset += size;
            }
        }
        None
    }
}

/// Try to parse a struct opening line: `struct Name {`
fn parse_struct_open(line: &str) -> Option<String> {
    let trimmed = line.trim();
    let rest = trimmed.strip_prefix("struct ")?;
    let rest = rest.trim();
    let name = rest.strip_suffix('{')?;
    let name = name.trim();
    if !name.is_empty() && name.chars().all(|c| is_ident(c)) {
        Some(name.to_string())
    } else {
        None
    }
}

/// Try to parse a struct field line: `name: type`
fn parse_struct_field(line: &str) -> Option<StructField> {
    let trimmed = line.trim();
    let colon_pos = trimmed.find(':')?;
    let name = trimmed[..colon_pos].trim().to_string();
    if name.is_empty() { return None; }
    let ty = trimmed[colon_pos + 1..].trim().trim_end_matches(',').trim().to_string();
    if ty.is_empty() { return None; }
    // Validate that we know this type.
    if struct_field_directive(&ty).is_none() { return None; }
    Some(StructField { name, ty })
}

/// Returns true if `c` can be part of an identifier (letter, digit, underscore).
fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Checks that the candidate match at `start..end` in `line` sits on word
/// boundaries — i.e. the character before `start` and after `end` (if any)
/// are NOT identifier characters.
/// Byte-level word boundary check for ASCII identifiers in potentially UTF-8 text.
fn is_word_boundary_bytes(bytes: &[u8], start: usize, end: usize) -> bool {
    if start > 0 {
        let prev = bytes[start - 1];
        // ASCII alphanumeric or underscore
        if prev.is_ascii_alphanumeric() || prev == b'_' {
            return false;
        }
    }
    if end < bytes.len() {
        let next = bytes[end];
        if next.is_ascii_alphanumeric() || next == b'_' {
            return false;
        }
    }
    true
}

fn is_word_boundary(line: &str, start: usize, end: usize) -> bool {
    if start > 0 {
        if let Some(prev) = line[..start].chars().last() {
            if is_ident(prev) {
                return false;
            }
        }
    }
    if end < line.len() {
        if let Some(next) = line[end..].chars().next() {
            if is_ident(next) {
                return false;
            }
        }
    }
    true
}

/// Replace all whole-word occurrences of custom register names in a string.
fn rename_registers(line: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut i = 0;
    let bytes = line.as_bytes();

    while i < bytes.len() {
        // Skip non-ASCII bytes (UTF-8 multi-byte chars can't be register names).
        if bytes[i] > 127 {
            // Find the full UTF-8 character and copy it.
            let ch_len = if bytes[i] & 0xE0 == 0xC0 { 2 }
            else if bytes[i] & 0xF0 == 0xE0 { 3 }
            else if bytes[i] & 0xF8 == 0xF0 { 4 }
            else { 1 };
            let end = (i + ch_len).min(bytes.len());
            result.push_str(&line[i..end]);
            i = end;
            continue;
        }

        let mut matched = false;

        for &(from, to) in REGISTER_MAP {
            let from_bytes = from.as_bytes();
            let end = i + from_bytes.len();
            if end <= bytes.len()
                && &bytes[i..end] == from_bytes
                && is_word_boundary_bytes(bytes, i, end)
            {
                result.push_str(to);
                i = end;
                matched = true;
                break;
            }
        }

        if !matched {
            result.push(bytes[i] as char);
            i += 1;
        }
    }

    result
}

/// Strip the inline comment from a line.
/// In .p source, comments start with `//`.
/// Returns (code_part, comment_body_after_marker).
/// `//` inside string literals (single or double quotes) is ignored.
fn split_comment(line: &str) -> (&str, &str) {
    let mut in_single = false;
    let mut in_double = false;
    let bytes = line.as_bytes();

    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'\'' if !in_double => in_single = !in_single,
            b'"'  if !in_single => in_double = !in_double,
            b'/'  if !in_single && !in_double => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    // Found `//` — return code before it, and the rest after `//`.
                    return (&line[..i], &line[i + 2..]);
                }
            }
            _ => {}
        }
    }
    (line, "")
}

/// Data type keyword mappings.
/// `(keyword, fasm_directive, append_suffix)`
/// `append_suffix` is added after the value (e.g. `, 13, 10` for str → CRLF).
const DATA_TYPE_MAP: &[(&str, &str, &str)] = &[
    ("str", "db", ""),
    ("i8",  "db", ""),
    ("u8",  "db", ""),
    ("i16", "dw", ""),
    ("u16", "dw", ""),
    ("i32", "dd", ""),
    ("u32", "dd", ""),
    ("i64", "dq", ""),
    ("u64", "dq", ""),
];

/// Find a whole-word occurrence of `keyword` in `code`, returning its byte
/// offset.  Skips matches inside identifiers.
fn find_keyword(code: &str, keyword: &str) -> Option<usize> {
    let mut start = 0;
    while let Some(rel) = code[start..].find(keyword) {
        let abs = start + rel;
        let end = abs + keyword.len();
        if is_word_boundary(code, abs, end) {
            return Some(abs);
        }
        start = end;
    }
    None
}

/// Transform Rust-like data types into fasm directives.
///
///   `msg str 'Hello'`   →  `msg db 'Hello'`
///   `    i64 10`         →  `    dq 10`
///   `count u32 0`        →  `count dd 0`
/// Process escape sequences in a string literal value part (e.g. ` 'Hello\n'`).
/// Converts `\n` → `, 10, '`, `\t` → `, 9, '`, `\r` → `, 13, '`, `\\` → `\`,
/// `\0` → `, 0, '`.
/// Returns the transformed value with fasmg-compatible byte insertions.
fn process_string_escapes(value_part: &str) -> String {
    // Find the opening quote
    let trimmed = value_part.trim();
    if !trimmed.starts_with('\'') && !trimmed.starts_with('"') {
        return value_part.to_string();
    }
    let quote_char = trimmed.as_bytes()[0] as char;
    let leading_space = &value_part[..value_part.len() - value_part.trim_start().len()];

    // Strip outer quotes
    let inner = &trimmed[1..trimmed.len()-1];

    // Build the result by processing escape sequences
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut chars = inner.chars().peekable();

    while let Some(ch) = chars.next() {
        if ch == '\\' {
            if let Some(&next) = chars.peek() {
                match next {
                    'n' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("10".to_string());
                    }
                    't' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("9".to_string());
                    }
                    'r' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("13".to_string());
                    }
                    '0' => {
                        chars.next();
                        if !current.is_empty() {
                            parts.push(format!("'{}'", current));
                            current.clear();
                        }
                        parts.push("0".to_string());
                    }
                    '\\' => {
                        chars.next();
                        current.push('\\');
                    }
                    '\'' => {
                        chars.next();
                        current.push('\'');
                    }
                    _ => {
                        current.push('\\');
                    }
                }
            } else {
                current.push('\\');
            }
        } else {
            current.push(ch);
        }
    }

    if !current.is_empty() {
        parts.push(format!("'{}'", current));
    }

    if parts.is_empty() {
        return format!("{}{}", leading_space, "''");
    }

    format!("{}{}", leading_space, parts.join(", "))
}

fn transform_data_types(code: &str) -> String {
    for &(keyword, directive, suffix) in DATA_TYPE_MAP {
        if let Some(pos) = find_keyword(code, keyword) {
            let before = &code[..pos];       // label + whitespace (or just indent)
            let after  = &code[pos + keyword.len()..]; // space + value(s) + trailing ws
            let value_end = after.trim_end().len();
            let value_part = &after[..value_end];   // " 'Hello'"
            let trail = &after[value_end..];         // trailing whitespace before comment

            // For strings, process escape sequences like \n, \t, etc.
            if keyword == "str" {
                let processed = process_string_escapes(value_part);
                return format!("{}{}{}{}{}", before, directive, processed, suffix, trail);
            }

            return format!("{}{}{}{}{}", before, directive, value_part, suffix, trail);
        }
    }
    code.to_string()
}

/// Check if `word` is one of our custom register names (before renaming).
fn is_custom_register(word: &str) -> bool {
    REGISTER_MAP.iter().any(|&(from, _)| from == word)
}

/// Transform assignment syntax:  `dest = source`  →  `mov dest, source`
///
/// Only triggers when:
/// - There is exactly one `=` (not `==`)
/// - The left-hand side (after trimming) is a known custom register name
///
/// If the LHS is NOT a custom register, the line is left as-is — it's likely
/// a fasm constant definition (`msg_len = $ - msg`).
fn transform_assignment(code: &str) -> String {
    // Don't touch `==` comparisons.
    if code.contains("==") {
        return code.to_string();
    }

    if let Some(eq_pos) = code.find('=') {
        let lhs_raw = &code[..eq_pos];
        let rhs_raw = &code[eq_pos + 1..];

        let lhs = lhs_raw.trim_end();
        let rhs = rhs_raw.trim_start();

        if lhs.is_empty() || rhs.is_empty() {
            return code.to_string();
        }

        let indent_len = lhs_raw.len() - lhs_raw.trim_start().len();
        let indent = &lhs_raw[..indent_len];
        let dest = lhs.trim_start();

        // Only transform if dest is a known custom register.
        if !is_custom_register(dest) {
            return code.to_string();
        }

        // Skip no-op `mov reg, reg` (e.g. when fn arg is already in the right register).
        if dest == rhs.trim_end() {
            return String::new();
        }

        // `&name` — address-of: in fasm labels are already addresses,
        // so just strip the `&`.
        let rhs_val = rhs.trim_end();
        let rhs_clean = if rhs_val.starts_with('&') {
            format!("{}{}", &rhs_val[1..], &rhs[rhs_val.len()..])
        } else {
            rhs.to_string()
        };

        format!("{}mov {}, {}", indent, dest, rhs_clean)
    } else {
        code.to_string()
    }
}

/// Transform function call syntax: `name()` → `call name`.
/// Matches `name()` where name is an identifier, preserving indentation.
/// Transform `os.name(args)` → syscall setup + `syscall`.
/// Returns `Some(expanded)` if matched, `None` otherwise.
fn transform_syscall(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let rest = trimmed.strip_prefix("os.")?;

    // Find `(`.
    let paren_pos = rest.find('(')?;
    let name = &rest[..paren_pos];
    let close_pos = rest.rfind(')')?;

    // Look up syscall number.
    let syscall_num = SYSCALL_MAP.iter()
        .find(|(n, _)| *n == name)
        .map(|(_, num)| *num)?;

    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let args_str = rest[paren_pos + 1..close_pos].trim();

    let mut lines = Vec::new();

    // ret0 = syscall_number
    lines.push(format!("{}ret0 = {}", indent, syscall_num));

    // Map arguments to registers, then reorder to avoid clobbering.
    if !args_str.is_empty() {
        let mut arg_assignments: Vec<(String, String)> = Vec::new();
        for (i, val) in args_str.split(',').enumerate() {
            if i >= SYSCALL_ARG_REGS.len() {
                break;
            }
            let val = val.trim();
            if !val.is_empty() {
                arg_assignments.push((SYSCALL_ARG_REGS[i].to_string(), val.to_string()));
            }
        }

        reorder_assignments(&mut arg_assignments);

        for (reg, val) in &arg_assignments {
            lines.push(format!("{}{} = {}", indent, reg, val));
        }
    }

    lines.push(format!("{}syscall", indent));
    Some(lines.join("\n"))
}

/// Transform `name(args)` → `mov rdi, arg1\nmov rsi, arg2\ncall name`.
/// Also handles `name()` (no args).
fn transform_call(code: &str) -> String {
    let trimmed = code.trim();

    // Find `(` — the name is everything before it (trimmed).
    if let Some(paren_pos) = trimmed.find('(') {
        let before = trimmed[..paren_pos].trim();

        // Name must be a single identifier, not `syscall`.
        if before.is_empty()
            || before.contains(' ')
            || !before.chars().all(|c| is_ident(c))
            || before == "syscall"
        {
            return code.to_string();
        }

        // Find matching `)`.
        let close_paren = trimmed.rfind(')');
        if close_paren.is_none() {
            return code.to_string();
        }
        let close_pos = close_paren.unwrap();

        // Everything after `)` should be whitespace only (trailing).
        let after_close = trimmed[close_pos + 1..].trim();
        if !after_close.is_empty() {
            return code.to_string();
        }

        let indent_len = code.len() - code.trim_start().len();
        let indent = &code[..indent_len];

        // Preserve trailing whitespace (before comment separator).
        let abs_close = code.rfind(')').unwrap() + 1;
        let trailing = &code[abs_close..];

        // Extract args between parens.
        let args_str = &trimmed[paren_pos + 1..close_pos].trim();
        if args_str.is_empty() {
            // `name()` → `call name`
            return format!("{}call {}{}", indent, before, trailing);
        }

        // `name(val1, val2)` → mov r0, val1 \n mov r1, val2 \n call name
        let mut arg_assignments: Vec<(String, String)> = Vec::new();
        for (i, val) in args_str.split(',').enumerate() {
            if i >= FN_ARG_REGS.len() {
                break;
            }
            let val = val.trim();
            if !val.is_empty() {
                arg_assignments.push((FN_ARG_REGS[i].to_string(), val.to_string()));
            }
        }

        reorder_assignments(&mut arg_assignments);

        let mut lines = Vec::new();
        for (reg, val) in &arg_assignments {
            lines.push(format!("{}{} = {}", indent, reg, val));
        }
        lines.push(format!("{}call {}{}", indent, before, trailing));
        return lines.join("\n");
    }

    code.to_string()
}

/// Replace argument names with their mapped register names (whole-word).
/// Uses the same word-boundary logic as `rename_registers`.
fn rename_args(line: &str, arg_map: &[(String, String)]) -> String {
    if arg_map.is_empty() {
        return line.to_string();
    }
    let mut result = String::with_capacity(line.len());
    let mut i = 0;
    let bytes = line.as_bytes();

    while i < bytes.len() {
        let mut matched = false;
        for (from, to) in arg_map {
            let from_bytes = from.as_bytes();
            if i + from_bytes.len() <= bytes.len()
                && &bytes[i..i + from_bytes.len()] == from_bytes
                && is_word_boundary(line, i, i + from_bytes.len())
            {
                result.push_str(to);
                i += from_bytes.len();
                matched = true;
                break;
            }
        }
        if !matched {
            result.push(bytes[i] as char);
            i += 1;
        }
    }
    result
}

/// Parse a `let name: type = value` or `let name: type` declaration.
/// Returns `Some((name, type_str, value))` on success.
/// When there is no `= value`, value is an empty string.
fn parse_let_decl(code: &str) -> Option<(String, String, String)> {
    let trimmed = code.trim();
    let rest = trimmed.strip_prefix("let ")?;
    let rest = rest.trim_start();

    // `name: type [= value]`
    let colon_pos = rest.find(':')?;
    let name = rest[..colon_pos].trim().to_string();
    if name.is_empty() {
        return None;
    }

    let after_colon = &rest[colon_pos + 1..];

    if let Some(eq_pos) = after_colon.find('=') {
        let var_type = after_colon[..eq_pos].trim().to_string();
        if var_type.is_empty() {
            return None;
        }
        let value = after_colon[eq_pos + 1..].trim().to_string();
        if value.is_empty() {
            return None;
        }
        Some((name, var_type, value))
    } else {
        // No `=`, just `let name: type`
        let var_type = after_colon.trim().to_string();
        if var_type.is_empty() {
            return None;
        }
        Some((name, var_type, String::new()))
    }
}

/// Check if `value` is a `.len()` method call on an identifier.
/// `msg.len()` → `Some("msg")`.
fn parse_len_method(value: &str) -> Option<&str> {
    let trimmed = value.trim();
    let rest = trimmed.strip_suffix(".len()")?;
    if !rest.is_empty() && rest.chars().all(|c| is_ident(c)) {
        Some(rest)
    } else {
        None
    }
}

/// Convert outer double quotes to single quotes: `"Hello"` → `'Hello'`.
/// Non-quoted values pass through unchanged.
fn double_to_single_quotes(s: &str) -> String {
    if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
        format!("'{}'", &s[1..s.len() - 1])
    } else {
        s.to_string()
    }
}

/// Transform `return val1, val2` → `mov rax, val1\nmov rdx, val2\nret`.
/// Also handles `return val1` (single return value) and bare `return`.
fn transform_return(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let rest = trimmed.strip_prefix("return")?;

    // `return` must be a whole word — not `return_value`.
    if let Some(c) = rest.chars().next() {
        if is_ident(c) {
            return None;
        }
    }

    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let rest = rest.trim();
    if rest.is_empty() {
        // bare `return` → `ret`
        return Some(format!("{}ret", indent));
    }

    let ret_regs = ["ret0", "ret1"];
    let mut lines = Vec::new();

    for (i, val) in rest.split(',').enumerate() {
        if i >= ret_regs.len() {
            break;
        }
        let val = val.trim();
        if !val.is_empty() {
            lines.push(format!("    {}{} = {}", indent, ret_regs[i], val));
        }
    }
    lines.push(format!("{}ret", indent));

    Some(lines.join("\n"))
}

/// Replace all whole-word occurrences of `from` with `to` in a line.
fn word_replace(line: &str, from: &str, to: &str) -> String {
    let mut result = String::with_capacity(line.len());
    let mut i = 0;
    let bytes = line.as_bytes();

    while i < bytes.len() {
        let end = i + from.len();
        if end <= bytes.len()
            && &line[i..end] == from
            && is_word_boundary(line, i, end)
        {
            result.push_str(to);
            i = end;
        } else {
            result.push(bytes[i] as char);
            i += 1;
        }
    }
    result
}

/// Replace bare struct field names with `[register + offset]` memory accesses.
/// `struct_params` maps (register_name, struct_type_name) for pointer params.
fn replace_struct_fields(
    line: &str,
    struct_params: &[(String, String)],
    struct_defs: &[StructDef],
) -> String {
    if struct_params.is_empty() {
        return line.to_string();
    }

    let mut result = line.to_string();
    for (reg, struct_name) in struct_params {
        if let Some(sdef) = struct_defs.iter().find(|s| s.name == *struct_name) {
            for field in &sdef.fields {
                if let Some(offset) = sdef.field_offset(&field.name) {
                    // Only replace if the field name actually appears as a word.
                    if find_keyword(&result, &field.name).is_none() {
                        continue;
                    }
                    let replacement = if offset == 0 {
                        format!("[{}]", reg)
                    } else {
                        format!("[{} + {}]", reg, offset)
                    };
                    result = word_replace(&result, &field.name, &replacement);
                }
            }
        }
    }
    result
}

/// Reorder assignment pairs to avoid register clobbering.
/// If assignment i writes to register R, and a later assignment j reads R
/// in its value, move j before i so it reads the old value.
fn reorder_assignments(assignments: &mut Vec<(String, String)>) {
    let n = assignments.len();
    if n <= 1 {
        return;
    }

    let mut changed = true;
    let mut safety = 0;
    while changed && safety < n * n {
        changed = false;
        safety += 1;
        for i in 0..assignments.len() - 1 {
            let dest_i = assignments[i].0.clone();
            for j in (i + 1)..assignments.len() {
                if find_keyword(&assignments[j].1, &dest_i).is_some() {
                    // j reads dest_i, but i writes to dest_i first → move j before i.
                    let moved = assignments.remove(j);
                    assignments.insert(i, moved);
                    changed = true;
                    break;
                }
            }
            if changed {
                break;
            }
        }
    }
}

// ── Condition parsing ───────────────────────────────────────────────

/// Parse a comparison condition like `x == 5`, `r0 > 10`, `a != b`.
/// Returns (lhs, operator, rhs).
fn parse_condition(cond: &str) -> Option<(String, String, String)> {
    // Order matters: check two-char operators before single-char ones.
    let ops = ["==", "!=", ">=", "<=", ">", "<"];
    for op in &ops {
        if let Some(pos) = cond.find(op) {
            let lhs = cond[..pos].trim().to_string();
            let rhs = cond[pos + op.len()..].trim().to_string();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some((lhs, op.to_string(), rhs));
            }
        }
    }
    None
}

/// Get the fasm jump instruction for the INVERSE of a comparison operator.
/// Used for if/else: jump to else when condition is FALSE.
fn jump_for_inverse(op: &str) -> &'static str {
    match op {
        "==" => "jne",
        "!=" => "je",
        "<"  => "jge",
        ">"  => "jle",
        "<=" => "jg",
        ">=" => "jl",
        _    => "jne",
    }
}

/// Get the fasm jump instruction for a comparison operator (direct match).
/// Used for match arms: jump to arm when condition is TRUE.
fn jump_for_direct(op: &str) -> &'static str {
    match op {
        "==" => "je",
        "!=" => "jne",
        "<"  => "jl",
        ">"  => "jg",
        "<=" => "jle",
        ">=" => "jge",
        _    => "je",
    }
}

/// Parse a range expression `a..b` for `for` loops.
/// Returns (start, end). Supports `a..=b` for inclusive range.
fn parse_range(expr: &str) -> Option<(String, String, bool)> {
    if let Some(pos) = expr.find("..=") {
        let start = expr[..pos].trim().to_string();
        let end = expr[pos + 3..].trim().to_string();
        if !start.is_empty() && !end.is_empty() {
            return Some((start, end, true)); // inclusive
        }
    } else if let Some(pos) = expr.find("..") {
        let start = expr[..pos].trim().to_string();
        let end = expr[pos + 2..].trim().to_string();
        if !start.is_empty() && !end.is_empty() {
            return Some((start, end, false)); // exclusive
        }
    }
    None
}

/// Inline arithmetic expression transform.
/// Converts `dest = a + b` → `mov dest, a` / `add dest, b`.
/// Supports +, -, *, /, %, &, |, ^, <<, >>.
/// Only handles simple `val OP val` — not nested expressions.
fn transform_inline_expr(indent: &str, dest: &str, expr: &str) -> Option<String> {
    // Two-char operators first.
    let ops: &[(&str, &str)] = &[
        ("<<", "shl"), (">>", "shr"),
    ];
    for &(op, instr) in ops {
        // Find operator NOT inside a string.
        if let Some(pos) = expr.find(op) {
            let lhs = expr[..pos].trim();
            let rhs = expr[pos + op.len()..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some(format!(
                    "{}mov {}, {}\n{}{} {}, {}",
                    indent, dest, lhs, indent, instr, dest, rhs
                ));
            }
        }
    }

    // Single-char operators.
    let single_ops: &[(char, &str)] = &[
        ('+', "add"), ('-', "sub"), ('*', "imul"),
        ('&', "and"), ('|', "or"),  ('^', "xor"),
    ];
    for &(op_char, instr) in single_ops {
        // Skip if preceded by another operator char (like `->`, `=>`, `==`).
        if let Some(pos) = expr.find(op_char) {
            if pos == 0 { continue; }
            // Check it's not part of a two-char operator.
            let prev = expr.as_bytes()[pos - 1];
            if prev == b'=' || prev == b'!' || prev == b'<' || prev == b'>'
                || prev == b'-' || prev == b'+' || prev == b'*'
                || prev == b'/' || prev == b'&' || prev == b'|' {
                continue;
            }
            let lhs = expr[..pos].trim();
            let rhs = expr[pos + 1..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                // Division and modulo need special handling (idiv uses rdx:rax).
                return Some(format!(
                    "{}mov {}, {}\n{}{} {}, {}",
                    indent, dest, lhs, indent, instr, dest, rhs
                ));
            }
        }
    }

    // Division: `/` → uses idiv (rax / operand, result in rax, remainder in rdx).
    if let Some(pos) = expr.find('/') {
        if pos > 0 && expr.as_bytes()[pos - 1] != b'/' {
            let lhs = expr[..pos].trim();
            let rhs = expr[pos + 1..].trim();
            if !lhs.is_empty() && !rhs.is_empty() {
                return Some(format!(
                    "{}mov rax, {}\n{}xor rdx, rdx\n{}mov rcx, {}\n{}idiv rcx\n{}mov {}, rax",
                    indent, lhs, indent, indent, rhs, indent, indent, dest
                ));
            }
        }
    }

    // Modulo: `%` → uses idiv, result in rdx.
    if let Some(pos) = expr.find('%') {
        let lhs = expr[..pos].trim();
        let rhs = expr[pos + 1..].trim();
        if !lhs.is_empty() && !rhs.is_empty() {
            return Some(format!(
                "{}mov rax, {}\n{}xor rdx, rdx\n{}mov rcx, {}\n{}idiv rcx\n{}mov {}, rdx",
                indent, lhs, indent, indent, rhs, indent, indent, dest
            ));
        }
    }

    None
}

// ── Control flow context ────────────────────────────────────────────

/// Tracks nested control flow blocks (loops, if/else, match, for).
#[derive(Clone, Debug)]
enum ControlBlock {
    /// `loop { }` — infinite loop.
    Loop {
        start_label: String,
        end_label: String,
    },
    /// `for x in a..b { }` — counted loop.
    For {
        start_label: String,
        end_label: String,
        counter_reg: String,  // hardware register for counter
    },
    /// `if cond { }` — conditional.
    If {
        else_label: String,   // label for else/else-if branch
        end_label: String,    // label after the entire if/else chain
    },
    /// `match val { }` — pattern matching.
    Match {
        value_expr: String,   // the expression being matched
        end_label: String,    // label after all arms
        arm_counter: usize,   // next arm number
        match_id: usize,      // unique id for arm labels
    },
}

// ── Line classification ─────────────────────────────────────────────

/// What kind of source line this is.
enum LineKind {
    /// `use 'file.inc'` → emitted as `include 'file.inc'` at the top.
    Use(String),
    /// `format ...` / `segment ...` / `entry ...` — legacy directives, dropped.
    Dropped,
    /// `fn name (args) {` — opens a function (code segment).
    FnOpen {
        /// The fasm label(s) to emit, e.g. `"entry _start\n_start:"`.
        header: String,
        /// Optional comment after `{`.
        comment: String,
        /// Argument name → register mappings for this function body.
        /// e.g. [("arg1", "r0"), ("arg2", "r1")]
        arg_map: Vec<(String, String)>,
        /// Struct pointer parameters: (register_name, struct_type_name).
        /// e.g. [("r1", "HelloStruct")] for `hs: &HelloStruct`.
        struct_params: Vec<(String, String)>,
    },
    /// `}` — closes a function.
    FnClose,
    /// An ordinary line (data or code depending on context).
    Normal(String),
}

/// Classify and transform a single source line.
fn classify_line(line: &str) -> LineKind {
    let (code, comment) = split_comment(line);
    let trimmed = code.trim();

    // ── `use 'file'` → include ──
    if let Some(rest) = trimmed.strip_prefix("use ") {
        let path = rest.trim();
        return LineKind::Use(format!("include {}", path));
    }

    // ── Drop legacy directives ──
    if trimmed.starts_with("format ")
        || trimmed.starts_with("segment ")
        || trimmed.starts_with("entry ")
        || trimmed.starts_with("section ")
        || trimmed.starts_with("global ")
    {
        return LineKind::Dropped;
    }

    // ── Closing brace ──
    if trimmed == "}" {
        return LineKind::FnClose;
    }

    // ── fn declaration ──
    if let Some(rest) = trimmed.strip_prefix("fn ") {
        let rest = rest.trim_start();
        if let Some(name_end) = rest.find(|c: char| c == '(' || c.is_whitespace()) {
            let name = &rest[..name_end];
            let after_name = rest[name_end..].trim();
            if !name.is_empty()
                && after_name.starts_with('(')
                && after_name.ends_with('{')
                && after_name.contains(')')
            {
                let header = if name == "main" {
                    "entry _start\n_start:".to_string()
                } else {
                    format!("{}:", name)
                };
                let cmt = if comment.is_empty() {
                    String::new()
                } else {
                    format!(" ;{}", rename_registers(comment))
                };

                // Parse arguments: `(arg1: type, arg2: type)`
                let paren_open = after_name.find('(').unwrap();
                let paren_close = after_name.find(')').unwrap();
                let args_str = &after_name[paren_open + 1..paren_close].trim();
                let mut arg_map = Vec::new();
                let mut struct_params = Vec::new();

                if !args_str.is_empty() {
                    for (i, arg) in args_str.split(',').enumerate() {
                        if i >= FN_ARG_REGS.len() {
                            break; // max 6 register args
                        }
                        let arg = arg.trim();
                        // `name: type` or just `name`
                        let (arg_name, arg_type) = if let Some(colon) = arg.find(':') {
                            (arg[..colon].trim(), arg[colon + 1..].trim())
                        } else {
                            (arg, "")
                        };
                        if !arg_name.is_empty() {
                            arg_map.push((arg_name.to_string(), FN_ARG_REGS[i].to_string()));
                        }
                        // Detect `&StructName` parameter types (not `&str`).
                        if arg_type.starts_with('&') && arg_type != "&str" {
                            let potential_struct = arg_type[1..].trim();
                            if !potential_struct.is_empty() {
                                struct_params.push((
                                    FN_ARG_REGS[i].to_string(),
                                    potential_struct.to_string(),
                                ));
                            }
                        }
                    }
                }

                return LineKind::FnOpen {
                    header,
                    comment: cmt,
                    arg_map,
                    struct_params,
                };
            }
        }
    }

    // ── `os.name(args)` syscall ──
    if let Some(syscall_code) = transform_syscall(code) {
        let processed: Vec<String> = syscall_code
            .split('\n')
            .map(|sub| {
                let s1 = transform_assignment(sub);
                rename_registers(&s1)
            })
            .collect();
        let code_out = processed.join("\n");

        let result = if comment.is_empty() {
            code_out
        } else {
            let comment_out = rename_registers(comment);
            format!("{} ;{}", code_out, comment_out)
        };
        return LineKind::Normal(result);
    }

    // ── `return` statement ──
    if let Some(ret_code) = transform_return(code) {
        // `return` may expand to multiple lines (mov + ret).
        // Each sub-line goes through assignment → register rename.
        let processed: Vec<String> = ret_code
            .split('\n')
            .map(|sub| {
                let s1 = transform_assignment(sub);
                rename_registers(&s1)
            })
            .collect();
        let code_out = processed.join("\n");

        let result = if comment.is_empty() {
            code_out
        } else {
            let comment_out = rename_registers(comment);
            format!("{} ;{}", code_out, comment_out)
        };
        return LineKind::Normal(result);
    }

    // ── Normal line: apply transforms ──
    let step1 = transform_data_types(code);
    let step2 = transform_assignment(&step1);
    let step3 = transform_call(&step2);

    // `transform_call` may produce multiple lines (arg setup + call).
    // Each sub-line goes through register rename.
    let code_out: String = step3
        .split('\n')
        .map(|sub| {
            let s = transform_assignment(sub);
            rename_registers(&s)
        })
        .collect::<Vec<_>>()
        .join("\n");

    let result = if comment.is_empty() {
        code_out
    } else {
        let comment_out = rename_registers(comment);
        format!("{};{}", code_out, comment_out)
    };

    LineKind::Normal(result)
}

/// Process the entire .p source into .asm output.
///
/// Layout of the output:
///   1. `include` lines (from `use`)
///   2. `format ELF64 executable 3`
///   3. `segment readable writeable` + all non-function lines
///   4. `segment readable executable` + all function lines
fn process_file(content: &str) -> String {
    process_file_with_base(content, None)
}

fn process_file_with_base(content: &str, source_dir: Option<&Path>) -> String {
    let mut includes: Vec<String> = Vec::new();
    let mut struct_defs: Vec<StructDef> = Vec::new();
    let mut data_lines: Vec<String> = Vec::new();
    let mut code_lines: Vec<String> = Vec::new();
    let mut in_function = false;
    let mut current_fn_name = String::new();
    let mut current_fn_saved_regs: usize = 0; // how many callee-saved regs were pushed
    let mut current_arg_map: Vec<(String, String)> = Vec::new();
    let mut current_local_map: Vec<(String, String)> = Vec::new();
    let mut local_var_count: usize = 0;

    // Struct definition parsing state.
    let mut in_struct = false;
    let mut current_struct_name = String::new();
    let mut current_struct_fields: Vec<StructField> = Vec::new();

    // Struct initialization with values state.
    let mut in_struct_init = false;
    let mut struct_init_name = String::new();
    let mut _struct_init_type = String::new();
    let mut struct_init_fields: Vec<(String, String)> = Vec::new(); // (field_name, raw_value)

    // Struct pointer params for the current function.
    let mut current_struct_params: Vec<(String, String)> = Vec::new(); // (register, struct_type)

    // Anonymous string counter.
    let mut anon_str_counter: usize = 0;

    // Control flow state.
    let mut control_stack: Vec<ControlBlock> = Vec::new();
    let mut label_counter: usize = 0;
    // Track brace depth for match arms (match body is special).
    let mut in_match_body = false;
    let mut match_arm_open = false; // true when inside a match arm's `{ ... }`

    // Helper closure to generate unique labels.
    let mut next_label = |prefix: &str| -> String {
        label_counter += 1;
        format!(".__{}_{}", prefix, label_counter)
    };

    for line in content.lines() {
        // ── Struct definition parsing ─────────────────────────────
        if in_struct {
            let trimmed = line.trim();
            if trimmed == "}" {
                struct_defs.push(StructDef {
                    name: current_struct_name.clone(),
                    fields: current_struct_fields.clone(),
                });
                in_struct = false;
                current_struct_name.clear();
                current_struct_fields.clear();
                continue;
            }
            // Skip empty lines inside struct definition.
            if trimmed.is_empty() { continue; }
            // Strip comments from field line.
            let (field_code, _) = split_comment(trimmed);
            if let Some(field) = parse_struct_field(field_code) {
                current_struct_fields.push(field);
            }
            continue;
        }

        // ── Struct initialization with values ─────────────────────
        if in_struct_init {
            let (field_code, _) = split_comment(line);
            let trimmed = field_code.trim();
            if trimmed == "}" {
                let combined_map_for_init: Vec<(String, String)> = if in_function {
                    current_local_map
                        .iter()
                        .chain(current_arg_map.iter())
                        .cloned()
                        .collect()
                } else {
                    Vec::new()
                };

                if !in_function {
                    // ── Global scope: emit initialized data directly in data segment ──
                    // Instead of `origin Point` + mov instructions, generate:
                    //   origin.x dq 0
                    //   origin.y dq 0
                    // This avoids needing code to initialize static data.

                    // Remove the uninitialized `name Type` line we pushed earlier.
                    let uninit_line = format!("{} {}", struct_init_name, _struct_init_type);
                    data_lines.retain(|l| l.trim() != uninit_line.trim());

                    // Look up the struct definition for field directives.
                    let sdef = struct_defs.iter().find(|s| s.name == _struct_init_type);

                    for (field_name, raw_value) in &struct_init_fields {
                        let value = raw_value.trim();

                        // Determine fasmg directive for this field.
                        let directive = if let Some(sd) = sdef {
                            sd.fields.iter()
                                .find(|f| f.name == *field_name)
                                .and_then(|f| struct_field_directive(&f.ty))
                                .map(|(d, _)| d)
                                .unwrap_or("dq")
                        } else {
                            "dq"
                        };

                        // Handle .len() method.
                        if let Some(source) = parse_len_method(value) {
                            let const_name = format!("__{}_len", source);
                            let const_line = format!("{} = $ - {}", const_name, source);
                            if !data_lines.iter().any(|l| l.trim() == const_line.trim()) {
                                if let Some(pos) = data_lines.iter().position(|l| {
                                    let t = l.trim();
                                    t.starts_with(&format!("{} ", source))
                                        && (t.contains(" db ") || t.contains(" dq ")
                                        || t.contains(" dd ") || t.contains(" dw "))
                                }) {
                                    let mut insert_pos = pos + 1;
                                    while insert_pos < data_lines.len()
                                        && data_lines[insert_pos].contains("= $ - ")
                                    {
                                        insert_pos += 1;
                                    }
                                    data_lines.insert(insert_pos, const_line);
                                } else {
                                    data_lines.push(const_line);
                                }
                            }
                            data_lines.push(format!("{}.{} {} {}", struct_init_name, field_name, directive, const_name));
                            continue;
                        }

                        // Handle `&"string"` — anonymous string literal.
                        if value.starts_with("&\"") && value.ends_with('"') {
                            let string_content = &value[2..value.len() - 1];
                            let label = format!("__anon_str_{}", anon_str_counter);
                            anon_str_counter += 1;
                            let escaped = process_string_escapes(&format!(" '{}'", string_content));
                            data_lines.push(format!("{} db{}", label, escaped));
                            data_lines.push(format!("{}.{} {} {}", struct_init_name, field_name, directive, label));
                            continue;
                        }

                        // Handle `&var` — address of variable.
                        let processed_value = if value.starts_with('&') {
                            value[1..].to_string()
                        } else {
                            value.to_string()
                        };

                        data_lines.push(format!("{}.{} {} {}", struct_init_name, field_name, directive, processed_value));
                    }
                } else {
                    // ── Function scope: emit mov instructions ──
                    let indent = "    ";
                    for (field_name, raw_value) in &struct_init_fields {
                        let value = raw_value.trim();

                        if let Some(source) = parse_len_method(value) {
                            let const_name = format!("__{}_len", source);
                            let const_line = format!("{} = $ - {}", const_name, source);
                            if !data_lines.iter().any(|l| l.trim() == const_line.trim()) {
                                if let Some(pos) = data_lines.iter().position(|l| {
                                    let t = l.trim();
                                    t.starts_with(&format!("{} ", source))
                                        && (t.contains(" db ") || t.contains(" dq ")
                                        || t.contains(" dd ") || t.contains(" dw "))
                                }) {
                                    let mut insert_pos = pos + 1;
                                    while insert_pos < data_lines.len()
                                        && data_lines[insert_pos].contains("= $ - ")
                                    {
                                        insert_pos += 1;
                                    }
                                    data_lines.insert(insert_pos, const_line);
                                } else {
                                    data_lines.push(const_line);
                                }
                            }
                            let mov_line = format!(
                                "{}mov qword [{}.{}], {}",
                                indent, struct_init_name, field_name, const_name
                            );
                            code_lines.push(rename_registers(&mov_line));
                            continue;
                        }

                        if value.starts_with("&\"") && value.ends_with('"') {
                            let string_content = &value[2..value.len() - 1];
                            let label = format!("__anon_str_{}", anon_str_counter);
                            anon_str_counter += 1;
                            let escaped = process_string_escapes(&format!(" '{}'", string_content));
                            data_lines.push(format!("{} db{}", label, escaped));
                            let mov_line = format!(
                                "{}mov qword [{}.{}], {}",
                                indent, struct_init_name, field_name, label
                            );
                            code_lines.push(rename_registers(&mov_line));
                            continue;
                        }

                        let processed_value = if value.starts_with('&') {
                            let var_name = &value[1..];
                            let renamed = if !combined_map_for_init.is_empty() {
                                rename_args(var_name, &combined_map_for_init)
                            } else {
                                var_name.to_string()
                            };
                            renamed
                        } else {
                            let renamed = if !combined_map_for_init.is_empty() {
                                rename_args(value, &combined_map_for_init)
                            } else {
                                value.to_string()
                            };
                            renamed
                        };

                        let mov_line = format!(
                            "{}mov qword [{}.{}], {}",
                            indent, struct_init_name, field_name, processed_value
                        );
                        code_lines.push(rename_registers(&mov_line));
                    }
                }

                in_struct_init = false;
                struct_init_fields.clear();
                continue;
            }

            // Parse field initializer: `field_name: value` or `field_name: value,`
            if let Some(colon_pos) = trimmed.find(':') {
                let fname = trimmed[..colon_pos].trim().to_string();
                let fvalue = trimmed[colon_pos + 1..].trim().trim_end_matches(',').trim().to_string();
                if !fname.is_empty() && !fvalue.is_empty() {
                    struct_init_fields.push((fname, fvalue));
                }
            }
            continue;
        }

        if let Some(sname) = parse_struct_open(line) {
            in_struct = true;
            current_struct_name = sname;
            current_struct_fields.clear();
            continue;
        }
        // Build combined rename map (locals shadow args).
        let combined_map: Vec<(String, String)> = if in_function {
            current_local_map
                .iter()
                .chain(current_arg_map.iter())
                .cloned()
                .collect()
        } else {
            Vec::new()
        };

        // ── Check for `let` BEFORE rename_args ──────────────────────
        // The `let` name is a declaration (must not be renamed), and
        // `.len()` refers to the original data label, not a register.
        let (raw_code, raw_comment) = split_comment(line);

        // ── Struct init with values: `let name: Type {` ──
        let raw_trimmed = raw_code.trim();
        if raw_trimmed.starts_with("let ") && raw_trimmed.ends_with('{') {
            let without_brace = raw_trimmed[..raw_trimmed.len() - 1].trim_end();
            if let Some((name, var_type, _)) = parse_let_decl(without_brace) {
                if struct_defs.iter().any(|s| s.name == var_type) {
                    in_struct_init = true;
                    struct_init_name = name.clone();
                    _struct_init_type = var_type.clone();
                    struct_init_fields.clear();
                    // Add struct instance to data segment.
                    data_lines.push(format!("{} {}", name, var_type));
                    continue;
                }
            }
        }

        if let Some((name, var_type, raw_value)) = parse_let_decl(raw_code) {
            let comment_suffix = if raw_comment.is_empty() {
                String::new()
            } else {
                let c = if !combined_map.is_empty() {
                    rename_args(raw_comment, &combined_map)
                } else {
                    raw_comment.to_string()
                };
                format!(" ;{}", rename_registers(&c))
            };

            // ── Struct instantiation: `let s: StructName` ──
            // Always in data segment (structs live in memory).
            let is_struct = struct_defs.iter().any(|s| s.name == var_type);
            if is_struct {
                data_lines.push(if comment_suffix.is_empty() {
                    format!("{} {}", name, var_type)
                } else {
                    format!("{} {}{}", name, var_type, comment_suffix)
                });
                continue;
            }

            // `let name: type` without value and not a struct — skip.
            if raw_value.is_empty() {
                continue;
            }

            // ── `.len()` method: `msg.len()` → `$ - msg` ──
            // Always uses the original label — it's a compile-time constant,
            // so it goes into the data segment (no register needed).
            if let Some(source) = parse_len_method(&raw_value) {
                data_lines.push(if comment_suffix.is_empty() {
                    format!("{} = $ - {}", name, source)
                } else {
                    format!("{} = $ - {}{}", name, source, comment_suffix)
                });
                continue;
            }

            // For the value part, apply rename_args (references to
            // args / previously-declared locals get renamed).
            let renamed_value = if !combined_map.is_empty() {
                rename_args(&raw_value, &combined_map)
            } else {
                raw_value.clone()
            };
            let value = double_to_single_quotes(&renamed_value);

            if in_function {
                let indent_len = line.len() - line.trim_start().len();
                let indent = &line[..indent_len];
                let is_string = var_type == "str";

                if is_string {
                    // String in function scope: emit global buffer in data segment.
                    let data_decl = format!("{} {} {}", name, var_type, value);
                    let transformed = transform_data_types(&data_decl);
                    data_lines.push(transformed);

                    // Allocate register for a pointer to the buffer.
                    if local_var_count < LOCAL_VAR_REGS.len() {
                        let reg = LOCAL_VAR_REGS[local_var_count];
                        local_var_count += 1;
                        current_local_map.push((name.clone(), reg.to_string()));

                        // `reg = &name` → `mov reg_hw, name`
                        let asgn = format!("{}{} = &{}", indent, reg, name);
                        let step1 = transform_assignment(&asgn);
                        let code_out = rename_registers(&step1);
                        if !code_out.trim().is_empty() {
                            code_lines.push(if comment_suffix.is_empty() {
                                code_out
                            } else {
                                format!("{}{}", code_out, comment_suffix)
                            });
                        }
                    }
                } else {
                    // Integer / pointer type: allocate register, emit mov.
                    if local_var_count < LOCAL_VAR_REGS.len() {
                        let reg = LOCAL_VAR_REGS[local_var_count];
                        local_var_count += 1;
                        current_local_map.push((name, reg.to_string()));

                        let asgn = format!("{}{} = {}", indent, reg, value);
                        let step1 = transform_assignment(&asgn);
                        let code_out = rename_registers(&step1);
                        if !code_out.trim().is_empty() {
                            code_lines.push(if comment_suffix.is_empty() {
                                code_out
                            } else {
                                format!("{}{}", code_out, comment_suffix)
                            });
                        }
                    } else {
                        // Out of registers — stack allocation placeholder.
                        code_lines.push(format!(
                            "{}; TODO: stack allocation for '{}'{}", indent, name, comment_suffix
                        ));
                    }
                }
            } else {
                // Global scope: convert `let name: type = value` → `name type value`
                // and pass through data-type transform.
                let data_decl = format!("{} {} {}", name, var_type, value);
                let transformed = transform_data_types(&data_decl);
                data_lines.push(if comment_suffix.is_empty() {
                    transformed
                } else {
                    format!("{}{}", transformed, comment_suffix)
                });
            }
            continue;
        }

        // ── Control flow: loop, for, if/else if/else, match, break, continue ──
        // These must be handled BEFORE classify_line because `}` has
        // different meanings depending on context.

        // Apply rename_args to the raw code for condition parsing.
        let cf_line = if !combined_map.is_empty() {
            rename_args(raw_code, &combined_map)
        } else {
            raw_code.to_string()
        };
        let cf_trimmed = cf_line.trim();

        let cf_indent_len = line.len() - line.trim_start().len();
        let cf_indent = &line[..cf_indent_len];

        // ── `break` ──
        if cf_trimmed == "break" {
            // Find the nearest loop/for on the control stack.
            let mut found = false;
            for block in control_stack.iter().rev() {
                match block {
                    ControlBlock::Loop { end_label, .. } |
                    ControlBlock::For { end_label, .. } => {
                        code_lines.push(format!("{}jmp {}", cf_indent, end_label));
                        found = true;
                        break;
                    }
                    _ => {}
                }
            }
            if !found {
                code_lines.push(format!("{}; ERROR: break outside loop", cf_indent));
            }
            continue;
        }

        // ── `continue` ──
        if cf_trimmed == "continue" {
            let mut found = false;
            for block in control_stack.iter().rev() {
                match block {
                    ControlBlock::Loop { start_label, .. } => {
                        code_lines.push(format!("{}jmp {}", cf_indent, start_label));
                        found = true;
                        break;
                    }
                    ControlBlock::For { start_label, counter_reg, .. } => {
                        // Increment counter, then jump to loop start (cmp).
                        code_lines.push(format!("{}inc {}", cf_indent, counter_reg));
                        code_lines.push(format!("{}jmp {}", cf_indent, start_label));
                        found = true;
                        break;
                    }
                    _ => {}
                }
            }
            if !found {
                code_lines.push(format!("{}; ERROR: continue outside loop", cf_indent));
            }
            continue;
        }

        // ── `loop {` ──
        if cf_trimmed == "loop {" || cf_trimmed.starts_with("loop {") {
            let start_label = next_label("loop");
            let end_label = next_label("loop_end");
            code_lines.push(format!("{}:", start_label));
            control_stack.push(ControlBlock::Loop {
                start_label,
                end_label,
            });
            continue;
        }

        // ── `for x in a..b {` ──
        if cf_trimmed.starts_with("for ") && cf_trimmed.ends_with('{') {
            // Parse: `for VAR in RANGE {`
            let body = &cf_trimmed[4..cf_trimmed.len() - 1].trim();
            if let Some(in_pos) = body.find(" in ") {
                let var_name = body[..in_pos].trim();
                let range_expr = body[in_pos + 4..].trim();

                if let Some((range_start, range_end, inclusive)) = parse_range(range_expr) {
                    let start_label = next_label("for");
                    let end_label = next_label("for_end");

                    // Allocate a register for the loop counter.
                    let counter_hw_reg;
                    if local_var_count < LOCAL_VAR_REGS.len() {
                        let reg = LOCAL_VAR_REGS[local_var_count];
                        local_var_count += 1;
                        current_local_map.push((var_name.to_string(), reg.to_string()));
                        counter_hw_reg = rename_registers(reg);
                    } else {
                        counter_hw_reg = "rcx".to_string(); // fallback
                    }

                    // Initialize counter: `mov counter, start`
                    let start_val = rename_registers(&range_start);
                    code_lines.push(format!("{}mov {}, {}", cf_indent, counter_hw_reg, start_val));

                    // Loop start label.
                    code_lines.push(format!("{}:", start_label));

                    // Compare and branch.
                    let end_val = rename_registers(&range_end);
                    if inclusive {
                        // for x in a..=b → exit when x > b
                        code_lines.push(format!("{}cmp {}, {}", cf_indent, counter_hw_reg, end_val));
                        code_lines.push(format!("{}jg {}", cf_indent, end_label));
                    } else {
                        // for x in a..b → exit when x >= b
                        code_lines.push(format!("{}cmp {}, {}", cf_indent, counter_hw_reg, end_val));
                        code_lines.push(format!("{}jge {}", cf_indent, end_label));
                    }

                    control_stack.push(ControlBlock::For {
                        start_label,
                        end_label,
                        counter_reg: counter_hw_reg,
                    });
                    continue;
                }
            }
        }

        // ── `if condition {` ──
        if cf_trimmed.starts_with("if ") && cf_trimmed.ends_with('{') {
            let cond_str = &cf_trimmed[3..cf_trimmed.len() - 1].trim();

            let else_label = next_label("else");
            let end_label = next_label("if_end");

            if let Some((lhs, op, rhs)) = parse_condition(cond_str) {
                let lhs_r = rename_registers(&lhs);
                let rhs_r = rename_registers(&rhs);
                let jmp_instr = jump_for_inverse(&op);
                code_lines.push(format!("{}cmp {}, {}", cf_indent, lhs_r, rhs_r));
                code_lines.push(format!("{}{} {}", cf_indent, jmp_instr, else_label));
            } else {
                // Single value: `if val {` → test val, val; jz else
                let val_r = rename_registers(cond_str);
                code_lines.push(format!("{}test {}, {}", cf_indent, val_r, val_r));
                code_lines.push(format!("{}jz {}", cf_indent, else_label));
            }

            control_stack.push(ControlBlock::If {
                else_label,
                end_label,
            });
            continue;
        }

        // ── `} else if condition {` ──
        if (cf_trimmed.starts_with("} else if ") || cf_trimmed.starts_with("}else if "))
            && cf_trimmed.ends_with('{')
        {
            // Close previous if/else-if block.
            if let Some(ControlBlock::If { else_label, end_label }) = control_stack.last().cloned() {
                // Jump over the else branch (from previous true block).
                code_lines.push(format!("{}jmp {}", cf_indent, end_label));
                // Else label for the previous condition.
                code_lines.push(format!("{}:", else_label));

                // Parse new condition.
                let start = if cf_trimmed.starts_with("}else") {
                    "}else if ".len()
                } else {
                    "} else if ".len()
                };
                let cond_str = cf_trimmed[start..cf_trimmed.len() - 1].trim();

                let new_else_label = next_label("else");

                if let Some((lhs, op, rhs)) = parse_condition(cond_str) {
                    let lhs_r = rename_registers(&lhs);
                    let rhs_r = rename_registers(&rhs);
                    let jmp_instr = jump_for_inverse(&op);
                    code_lines.push(format!("{}cmp {}, {}", cf_indent, lhs_r, rhs_r));
                    code_lines.push(format!("{}{} {}", cf_indent, jmp_instr, new_else_label));
                } else {
                    let val_r = rename_registers(cond_str);
                    code_lines.push(format!("{}test {}, {}", cf_indent, val_r, val_r));
                    code_lines.push(format!("{}jz {}", cf_indent, new_else_label));
                }

                // Update the control block.
                control_stack.pop();
                control_stack.push(ControlBlock::If {
                    else_label: new_else_label,
                    end_label,
                });
            }
            continue;
        }

        // ── `} else {` ──
        if cf_trimmed == "} else {" || cf_trimmed == "}else{" || cf_trimmed == "} else{" {
            if let Some(ControlBlock::If { else_label, end_label }) = control_stack.last().cloned() {
                // Jump over else block.
                code_lines.push(format!("{}jmp {}", cf_indent, end_label));
                // Else label.
                code_lines.push(format!("{}:", else_label));

                // Replace with a block that only has end_label (no more else).
                control_stack.pop();
                control_stack.push(ControlBlock::If {
                    else_label: String::new(), // no more else
                    end_label,
                });
            }
            continue;
        }

        // ── `match expr {` ──
        if cf_trimmed.starts_with("match ") && cf_trimmed.ends_with('{') {
            let expr = cf_trimmed[6..cf_trimmed.len() - 1].trim().to_string();
            let end_label = next_label("match_end");
            // Extract the unique counter from the end_label (e.g., ".__match_end_7" → 7)
            let mid = end_label.rsplit('_').next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);

            control_stack.push(ControlBlock::Match {
                value_expr: rename_registers(&expr),
                end_label,
                arm_counter: 0,
                match_id: mid,
            });
            in_match_body = true;
            continue;
        }

        // ── Match arm: `pattern => {` or `pattern => statement` ──
        if in_match_body && !match_arm_open {
            // Look for `=>` to identify match arms.
            if let Some(arrow_pos) = cf_trimmed.find("=>") {
                let pattern = cf_trimmed[..arrow_pos].trim();
                let body_part = cf_trimmed[arrow_pos + 2..].trim();

                if let Some(ControlBlock::Match { value_expr, end_label, arm_counter, match_id }) =
                    control_stack.last_mut()
                {
                    *arm_counter += 1;
                    let arm_num = *arm_counter;
                    let next_arm_label = format!(".__match_arm_{}_{}", match_id, arm_num + 1);
                    let val = value_expr.clone();
                    let end = end_label.clone();

                    if pattern == "_" {
                        // Default arm — no comparison needed.
                    } else {
                        // Compare value with pattern.
                        let pat_r = rename_registers(pattern);
                        code_lines.push(format!("{}cmp {}, {}", cf_indent, val, pat_r));
                        code_lines.push(format!("{}jne {}", cf_indent, next_arm_label));
                    }

                    if body_part == "{" {
                        // Multi-line arm: `pattern => {`
                        match_arm_open = true;
                    } else if !body_part.is_empty() {
                        // Single-line arm: `pattern => statement`
                        let stmt = body_part.trim_end_matches(',');
                        let processed = rename_registers(stmt);
                        let step1 = transform_assignment(&processed);
                        let step2 = transform_call(&step1);
                        let code_out = rename_registers(&step2);
                        code_lines.push(format!("    {}{}", cf_indent, code_out));
                        code_lines.push(format!("{}jmp {}", cf_indent, end));
                        // Next arm label after this arm's code.
                        if pattern != "_" {
                            code_lines.push(format!("{}:", next_arm_label));
                        }
                    }
                    // For multi-line arms, next_arm_label is emitted on `}`
                }
                continue;
            }
        }

        // ── Closing `}` — context-dependent ──
        if cf_trimmed == "}" {
            // Check if this closes a match arm.
            if match_arm_open {
                match_arm_open = false;
                // Jump to end of match after this arm's body.
                if let Some(ControlBlock::Match { end_label, arm_counter, match_id, .. }) = control_stack.last() {
                    code_lines.push(format!("{}jmp {}", cf_indent, end_label));
                    // Emit next arm label so the next arm can be jumped to.
                    let next_label = format!(".__match_arm_{}_{}", match_id, arm_counter + 1);
                    code_lines.push(format!("{}:", next_label));
                }
                continue;
            }

            // Check if this closes a control flow block.
            if let Some(block) = control_stack.last().cloned() {
                match block {
                    ControlBlock::Loop { start_label, end_label } => {
                        code_lines.push(format!("{}jmp {}", cf_indent, start_label));
                        code_lines.push(format!("{}:", end_label));
                        control_stack.pop();
                        continue;
                    }
                    ControlBlock::For { start_label, end_label, counter_reg } => {
                        // Increment counter and jump back.
                        code_lines.push(format!("{}inc {}", cf_indent, counter_reg));
                        code_lines.push(format!("{}jmp {}", cf_indent, start_label));
                        code_lines.push(format!("{}:", end_label));
                        control_stack.pop();
                        continue;
                    }
                    ControlBlock::If { else_label, end_label } => {
                        if !else_label.is_empty() {
                            // No else block was provided; else_label = end_label.
                            code_lines.push(format!("{}:", else_label));
                        }
                        code_lines.push(format!("{}:", end_label));
                        control_stack.pop();
                        continue;
                    }
                    ControlBlock::Match { end_label, .. } => {
                        code_lines.push(format!("{}:", end_label));
                        control_stack.pop();
                        in_match_body = false;
                        continue;
                    }
                }
            }
            // If not part of control flow, fall through to normal `}` handling
            // (function close).
        }

        // ── Inline expressions: `dest = a + b` etc ──
        // Check if this is an assignment with an arithmetic expression.
        if in_function && cf_trimmed.contains('=') && !cf_trimmed.contains("==") {
            if let Some(eq_pos) = cf_trimmed.find('=') {
                let lhs = cf_trimmed[..eq_pos].trim();
                let rhs = cf_trimmed[eq_pos + 1..].trim();
                if is_custom_register(lhs) && !rhs.is_empty() {
                    // Try to parse as an inline expression.
                    let rhs_renamed = rename_registers(rhs);
                    if let Some(expr_code) = transform_inline_expr(cf_indent, &rename_registers(lhs), &rhs_renamed) {
                        // Apply register renaming and filter noop moves.
                        for sub in expr_code.split('\n') {
                            let trimmed_sub = sub.trim();
                            if trimmed_sub.is_empty() {
                                continue;
                            }
                            // Skip noop `mov X, X`
                            if trimmed_sub.starts_with("mov ") {
                                let operands = &trimmed_sub[4..];
                                if let Some(comma) = operands.find(',') {
                                    let dest_r = operands[..comma].trim();
                                    let src_r = operands[comma + 1..].trim();
                                    if dest_r == src_r {
                                        continue;
                                    }
                                }
                            }
                            code_lines.push(sub.to_string());
                        }
                        continue;
                    }
                }
            }
        }

        // ── Normal line: apply rename_args, then struct field replacement, then classify ──
        let line_to_process = if !combined_map.is_empty() {
            rename_args(line, &combined_map)
        } else {
            line.to_string()
        };

        // Replace bare struct field names with [register + offset] memory accesses.
        let line_to_process = if !current_struct_params.is_empty() {
            replace_struct_fields(&line_to_process, &current_struct_params, &struct_defs)
        } else {
            line_to_process
        };

        match classify_line(&line_to_process) {
            LineKind::Use(inc) => {
                // If a source directory is known, resolve the include path
                // so that fasmg finds the file regardless of .asm location.
                if let Some(base) = source_dir {
                    let inc_resolved = if inc.starts_with("include ") {
                        let path_part = inc["include ".len()..].trim();
                        let unquoted = path_part.trim_matches(|c| c == '\'' || c == '"');
                        // Walk up from source_dir looking for the include file.
                        let mut found = None;
                        let mut search_dir = Some(base);
                        while let Some(dir) = search_dir {
                            let candidate = dir.join(unquoted);
                            if candidate.exists() {
                                found = Some(candidate);
                                break;
                            }
                            search_dir = dir.parent();
                        }
                        if let Some(abs_path) = found {
                            format!("include '{}'", abs_path.display())
                        } else {
                            inc // keep original if not found anywhere
                        }
                    } else {
                        inc
                    };
                    includes.push(inc_resolved);
                } else {
                    includes.push(inc);
                }
            }
            LineKind::Dropped => {
                // silently removed
            }
            LineKind::FnOpen {
                header,
                comment,
                arg_map,
                struct_params,
            } => {
                in_function = true;
                // Extract function name from header (e.g. "greet:" or "entry _start\n_start:")
                current_fn_name = header.split(':').next()
                    .unwrap_or("")
                    .split('\n').last()
                    .unwrap_or("")
                    .trim()
                    .to_string();

                // Filter struct_params to only include known struct types.
                current_struct_params = struct_params
                    .iter()
                    .filter(|(_, sname)| struct_defs.iter().any(|s| s.name == *sname))
                    .cloned()
                    .collect();
                current_local_map.clear();
                local_var_count = 0;
                code_lines.push(format!("{}{}", header, comment));

                // For non-main functions with arguments, save args in callee-saved regs.
                // This prevents syscalls/calls inside the function from clobbering args.
                current_fn_saved_regs = 0;
                if current_fn_name != "_start" && !arg_map.is_empty() {
                    let n = arg_map.len().min(CALLEE_SAVED_REGS.len());
                    current_fn_saved_regs = n;
                    for i in 0..n {
                        let callee_reg = CALLEE_SAVED_REGS[i];
                        // Push to save original value of callee-saved reg.
                        code_lines.push(format!("    push {}", callee_reg));
                    }
                    // Map arg names to callee-saved regs and copy values.
                    let mut new_arg_map = Vec::new();
                    for (i, (arg_name, _caller_reg)) in arg_map.iter().enumerate() {
                        if i >= n { break; }
                        let callee_reg = CALLEE_SAVED_REGS[i];
                        let caller_x86 = rename_registers(FN_ARG_REGS[i]);
                        code_lines.push(format!("    mov {}, {}", callee_reg, caller_x86));
                        // Map argument name to the CALLEE-SAVED register name.
                        new_arg_map.push((arg_name.clone(), callee_reg.to_string()));
                    }
                    current_arg_map = new_arg_map;
                } else {
                    current_arg_map = arg_map;
                }
            }
            LineKind::FnClose => {
                in_function = false;
                // Emit pop + ret at the end of every function except main.
                if current_fn_name != "_start" {
                    // Pop callee-saved registers in reverse order.
                    for i in (0..current_fn_saved_regs).rev() {
                        code_lines.push(format!("    pop {}", CALLEE_SAVED_REGS[i]));
                    }
                    if let Some(last) = code_lines.last() {
                        let lt = last.trim();
                        if lt != "ret" {
                            code_lines.push("    ret".to_string());
                        }
                    }
                }
                current_arg_map.clear();
                current_local_map.clear();
                current_struct_params.clear();
                current_fn_saved_regs = 0;
                local_var_count = 0;
            }
            LineKind::Normal(transformed) => {
                // Multi-line expansions (syscall, return, call with args)
                // may contain embedded newlines. Split and add each,
                // filtering out empty lines from noop elimination.
                let target = if in_function { &mut code_lines } else { &mut data_lines };
                if transformed.contains('\n') {
                    for sub in transformed.split('\n') {
                        if !sub.trim().is_empty() {
                            target.push(sub.to_string());
                        }
                    }
                } else {
                    target.push(transformed);
                }
            }
        }
    }

    let mut out = String::new();

    // 1. Includes
    for inc in &includes {
        out.push_str(inc);
        out.push('\n');
    }
    if !includes.is_empty() {
        out.push('\n');
    }

    // 2. Format
    out.push_str("format ELF64 executable 3\n");

    // 3. Struct definitions
    for sd in &struct_defs {
        out.push('\n');
        out.push_str(&sd.to_fasm());
    }

    // 4. Data segment
    let has_data = data_lines.iter().any(|l| !l.trim().is_empty());
    if has_data {
        out.push_str("\nsegment readable writeable\n");
        for line in &data_lines {
            out.push_str(line);
            out.push('\n');
        }
    }

    // 5. Code segment
    if !code_lines.is_empty() {
        out.push_str("\nsegment readable executable\n");
        for line in &code_lines {
            out.push_str(line);
            out.push('\n');
        }
    }

    out
}

/// Legacy single-line API used by unit tests.
#[cfg(test)]
fn process_line(line: &str) -> String {
    match classify_line(line) {
        LineKind::Use(inc) => inc,
        LineKind::Dropped => String::new(),
        LineKind::FnOpen {
            header, comment, ..
        } => format!("{}{}", header, comment),
        LineKind::FnClose => String::new(),
        LineKind::Normal(s) => s,
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() != 2 {
        eprintln!("Usage: {} <input.p>", args[0]);
        process::exit(1);
    }

    let input_path = Path::new(&args[1]);

    match input_path.extension().and_then(|e| e.to_str()) {
        Some("p") => {}
        _ => {
            eprintln!("Error: input file must have .p extension");
            process::exit(1);
        }
    }

    let output_path = input_path.with_extension("asm");

    let content = match fs::read_to_string(input_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error reading {}: {}", input_path.display(), e);
            process::exit(1);
        }
    };

    let source_dir = input_path.parent().and_then(|p| {
        // Canonicalize so relative paths like "examples/globstr/demo.p" resolve properly.
        p.canonicalize().ok()
    });
    let output = process_file_with_base(&content, source_dir.as_deref());

    if let Err(e) = fs::write(&output_path, &output) {
        eprintln!("Error writing {}: {}", output_path.display(), e);
        process::exit(1);
    }

    println!("{} -> {}", input_path.display(), output_path.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Register renaming ---

    #[test]
    fn basic_replacements() {
        assert_eq!(rename_registers("mov r0, r1"), "mov rdi, rsi");
        assert_eq!(rename_registers("mov ret0, ret1"), "mov rax, rdx");
    }

    #[test]
    fn no_partial_match() {
        assert_eq!(rename_registers("r01"), "r01");
        assert_eq!(rename_registers("str0"), "str0");
        assert_eq!(rename_registers("xr0y"), "xr0y");
        assert_eq!(rename_registers("ret0x"), "ret0x");
        assert_eq!(rename_registers("aret0"), "aret0");
    }

    #[test]
    fn boundary_with_punctuation() {
        assert_eq!(rename_registers("[r0]"), "[rdi]");
        assert_eq!(rename_registers("r0,r1"), "rdi,rsi");
        assert_eq!(rename_registers("r0+r1"), "rdi+rsi");
        assert_eq!(rename_registers("(ret0)"), "(rax)");
    }

    #[test]
    fn start_and_end_of_line() {
        assert_eq!(rename_registers("r0"), "rdi");
        assert_eq!(rename_registers("ret1"), "rdx");
    }

    #[test]
    fn local_registers() {
        assert_eq!(rename_registers("mov l0, l1"), "mov r11, r8");
        assert_eq!(rename_registers("add l2, l3"), "add r9, r10");
    }

    #[test]
    fn local_no_partial() {
        assert_eq!(rename_registers("l10"), "l10");
        assert_eq!(rename_registers("xl1"), "xl1");
        assert_eq!(rename_registers("val0"), "val0");
    }

    // --- Assignment transform ---

    #[test]
    fn simple_assignment() {
        assert_eq!(process_line("r0 = r1"), "mov rdi, rsi");
        assert_eq!(process_line("ret0 = 42"), "mov rax, 42");
        assert_eq!(process_line("r0 = [rbp-8]"), "mov rdi, [rbp-8]");
    }

    #[test]
    fn assignment_with_indent() {
        assert_eq!(process_line("    r0 = r1"), "    mov rdi, rsi");
        assert_eq!(process_line("\tret0 = 1"), "\tmov rax, 1");
    }

    #[test]
    fn assignment_with_comment() {
        assert_eq!(
            process_line("    r0 = r1  // r0 gets r1"),
            "    mov rdi, rsi  ; rdi gets rsi"
        );
    }

    #[test]
    fn no_assignment_plain_instruction() {
        // Lines without `=` pass through unchanged (except register rename).
        assert_eq!(process_line("add r0, r1"), "add rdi, rsi");
        assert_eq!(process_line("push r0"), "push rdi");
        assert_eq!(process_line("ret"), "ret");
    }

    #[test]
    fn double_equals_not_transformed() {
        assert_eq!(process_line("cmp r0 == r1"), "cmp rdi == rsi");
    }

    #[test]
    fn fasm_constant_not_transformed() {
        // `msg_len = $ - msg` is a fasm constant, not a mov.
        assert_eq!(process_line("msg_len = $ - msg"), "msg_len = $ - msg");
        assert_eq!(process_line("    SIZE = 4096"), "    SIZE = 4096");
    }

    #[test]
    fn address_of_operator() {
        // `&msg` → strip `&`, fasm labels are already addresses.
        assert_eq!(process_line("r0 = &msg"), "mov rdi, msg");
        assert_eq!(process_line("    r1 = &buffer"), "    mov rsi, buffer");
    }

    #[test]
    fn address_of_with_comment() {
        assert_eq!(
            process_line("r1 = &msg  // pointer"),
            "mov rsi, msg  ; pointer"
        );
    }

    #[test]
    fn full_line_mixed() {
        assert_eq!(
            process_line("    ret0 = l1  // return value = local 1"),
            "    mov rax, r8  ; return value = local 1"
        );
    }

    // --- Data type transforms ---

    #[test]
    fn str_to_db_crlf() {
        assert_eq!(process_line("str 'Hello'"), "db 'Hello'");
        assert_eq!(
            process_line("msg str 'Hello'"),
            "msg db 'Hello'"
        );
    }

    #[test]
    fn str_with_label_and_comment() {
        assert_eq!(
            process_line("greeting str 'Hi'  // a greeting"),
            "greeting db 'Hi'  ; a greeting"
        );
    }

    #[test]
    fn i64_to_dq() {
        assert_eq!(process_line("i64 10"), "dq 10");
        assert_eq!(process_line("count i64 10"), "count dq 10");
        assert_eq!(process_line("    i64 0xFF"), "    dq 0xFF");
    }

    #[test]
    fn all_int_types() {
        assert_eq!(process_line("i8 42"), "db 42");
        assert_eq!(process_line("u8 42"), "db 42");
        assert_eq!(process_line("i16 1000"), "dw 1000");
        assert_eq!(process_line("u16 1000"), "dw 1000");
        assert_eq!(process_line("i32 100000"), "dd 100000");
        assert_eq!(process_line("u32 100000"), "dd 100000");
        assert_eq!(process_line("u64 0"), "dq 0");
    }

    #[test]
    fn data_type_no_partial() {
        // "i64" inside "mi64" or "i640" should NOT match.
        assert_eq!(process_line("mi64 10"), "mi64 10");
        assert_eq!(process_line("i640 10"), "i640 10");
    }

    #[test]
    fn slash_in_string_not_comment() {
        // `//` inside quotes is part of the string, not a comment.
        assert_eq!(
            process_line("msg str 'http://x'"),
            "msg db 'http://x'"
        );
    }

    #[test]
    fn semicolon_passthrough() {
        // A bare semicolon in code (no `//`) is NOT a comment in .p syntax.
        // It passes through as-is (fasm uses it for other things).
        assert_eq!(process_line("db 'a;b'"), "db 'a;b'");
    }

    #[test]
    fn comment_converted() {
        // `//` becomes `;` in output.
        assert_eq!(process_line("nop // do nothing"), "nop ; do nothing");
        assert_eq!(process_line("// full line comment"), "; full line comment");
    }

    // --- Function declarations ---

    #[test]
    fn fn_decl_basic() {
        assert_eq!(process_line("fn my_func () {"), "my_func:");
    }

    #[test]
    fn fn_main_becomes_entry_start() {
        assert_eq!(process_line("fn main () {"), "entry _start\n_start:");
    }

    #[test]
    fn entry_start_stripped() {
        assert_eq!(process_line("entry _start"), "");
    }

    #[test]
    fn segment_stripped() {
        assert_eq!(process_line("segment readable writeable"), "");
        assert_eq!(process_line("segment readable executable"), "");
    }

    #[test]
    fn format_stripped() {
        assert_eq!(process_line("format ELF64 executable 3"), "");
    }

    #[test]
    fn use_to_include() {
        assert_eq!(process_line("use 'format.inc'"), "include 'format.inc'");
    }

    #[test]
    fn fn_decl_with_indent() {
        // Indentation is not preserved on fn decls (labels are top-level).
        assert_eq!(process_line("    fn helper () {"), "helper:");
    }

    #[test]
    fn fn_decl_spacing_variants() {
        // Various whitespace around parens.
        assert_eq!(process_line("fn foo() {"), "foo:");
        assert_eq!(process_line("fn foo () {"), "foo:");
        assert_eq!(process_line("fn foo (  ) {"), "foo:");
    }

    #[test]
    fn fn_decl_with_comment() {
        assert_eq!(
            process_line("fn _start () { // entry point"),
            "_start: ; entry point"
        );
    }

    #[test]
    fn closing_brace() {
        assert_eq!(process_line("}"), "");
        assert_eq!(process_line("  }"), "");
    }

    #[test]
    fn not_fn_decl() {
        // `fn` inside a word should not trigger.
        assert_eq!(process_line("call my_fn"), "call my_fn");
    }

    // --- Function calls ---

    #[test]
    fn call_basic() {
        assert_eq!(process_line("print_hello()"), "call print_hello");
    }

    #[test]
    fn call_with_indent() {
        assert_eq!(process_line("    print_hello()"), "    call print_hello");
    }

    #[test]
    fn call_with_comment() {
        assert_eq!(
            process_line("print_hello() // call it"),
            "call print_hello ; call it"
        );
    }

    #[test]
    fn call_not_syscall() {
        // `syscall` should NOT become `call syscall`.
        assert_eq!(process_line("syscall"), "syscall");
    }

    #[test]
    fn call_not_fn_decl() {
        // `fn name () {` is a declaration, not a call.
        assert_eq!(process_line("fn foo () {"), "foo:");
    }

    #[test]
    fn no_registers_line() {
        let line = "nop";
        assert_eq!(process_line(line), line);
    }

    // --- Full file processing ---

    #[test]
    fn process_file_hello_world() {
        let input = "\
use 'format.inc'

msg str 'Hello, World!'
msg_len = $ - msg

fn main () {
    // write(stdout, msg, msg_len)
    ret0 = 1            // sys_write
    r0 = 1              // fd = stdout
    r1 = msg            // buffer
    ret1 = msg_len      // length
    syscall

    // exit(0)
    ret0 = 60           // sys_exit
    r0 = 0              // code = 0
    syscall
}
";

        let output = process_file(input);

        // Check key parts of the output.
        assert!(output.starts_with("include 'format.inc'\n"));
        assert!(output.contains("format ELF64 executable 3\n"));
        assert!(output.contains("segment readable writeable\n"));
        assert!(output.contains("msg db 'Hello, World!'\n"));
        assert!(output.contains("msg_len = $ - msg\n"));
        assert!(output.contains("segment readable executable\n"));
        assert!(output.contains("entry _start\n_start:\n"));
        assert!(output.contains("    mov rax, 1"));
        assert!(output.contains("    mov rdi, 1"));
        assert!(output.contains("    mov rsi, msg"));
        assert!(output.contains("    mov rdx, msg_len"));
        // No `use` or `fn` or `}` in output.
        assert!(!output.contains("use "));
        assert!(!output.contains("fn "));
        assert!(!output.contains('}'));
        // Comments are `;` not `//`.
        assert!(!output.contains("//"));
        assert!(output.contains("; sys_write"));
    }

    #[test]
    fn process_file_multiple_functions() {
        let input = "\
use 'format.inc'

msg str 'Hi'

fn helper () {
    ret0 = 1
}

fn main () {
    ret0 = 60
    r0 = 0
    syscall
}
";

        let output = process_file(input);
        assert!(output.contains("helper:\n"));
        assert!(output.contains("entry _start\n_start:\n"));
        // Both functions' bodies in code segment.
        assert!(output.contains("segment readable executable\n"));
        // Data in data segment.
        assert!(output.contains("segment readable writeable\n"));
        assert!(output.contains("msg db 'Hi'\n"));
    }

    #[test]
    fn process_file_strips_legacy_directives() {
        let input = "\
use 'format.inc'

format ELF64 executable 3

segment readable writeable
msg str 'test'

segment readable executable

fn main () {
    syscall
}
";

        let output = process_file(input);
        // Should have exactly one of each auto-generated directive.
        assert_eq!(output.matches("format ELF64 executable 3").count(), 1);
        assert_eq!(output.matches("segment readable writeable").count(), 1);
        assert_eq!(output.matches("segment readable executable").count(), 1);
    }

    // --- Return statement ---

    #[test]
    fn return_single_value() {
        assert_eq!(
            process_line("    return 4"),
            "        mov rax, 4\n    ret"
        );
    }

    #[test]
    fn return_two_values() {
        assert_eq!(
            process_line("    return 4, 10"),
            "        mov rax, 4\n        mov rdx, 10\n    ret"
        );
    }

    #[test]
    fn return_bare() {
        assert_eq!(process_line("    return"), "    ret");
    }

    #[test]
    fn return_with_comment() {
        // Note: `ret0`/`ret1` in comment also get renamed to `rax`/`rdx`.
        assert_eq!(
            process_line("    return 4, 10 // ret0, ret1"),
            "        mov rax, 4\n        mov rdx, 10\n    ret ; rax, rdx"
        );
    }

    #[test]
    fn return_not_partial() {
        // `return_code` should NOT match.
        assert_eq!(process_line("return_code"), "return_code");
    }

    // --- Call with arguments ---

    #[test]
    fn call_with_args() {
        assert_eq!(
            process_line("    a(5, 10)"),
            "    mov rdi, 5\n    mov rsi, 10\n    call a"
        );
    }

    #[test]
    fn call_with_one_arg() {
        assert_eq!(
            process_line("    foo(42)"),
            "    mov rdi, 42\n    call foo"
        );
    }

    #[test]
    fn call_with_register_arg() {
        assert_eq!(
            process_line("    foo(ret0)"),
            "    mov rdi, rax\n    call foo"
        );
    }

    // --- Function arguments (file-level) ---

    #[test]
    fn process_file_fn_args() {
        let input = "\
fn add (x: i64, y: i64) {
    ret0 = x
    add ret0, y
    return ret0
}
";
        let output = process_file(input);
        // `x` → `rbx` (callee-saved), `y` → `rbp` (callee-saved)
        assert!(output.contains("push rbx"));        // save callee-saved regs
        assert!(output.contains("push rbp"));
        assert!(output.contains("mov rbx, rdi"));    // copy x from rdi to rbx
        assert!(output.contains("mov rbp, rsi"));    // copy y from rsi to rbp
        assert!(output.contains("mov rax, rbx"));    // ret0 = x → mov rax, rbx
        assert!(output.contains("add rax, rbp"));    // add ret0, y → add rax, rbp
        assert!(output.contains("pop rbp"));         // restore callee-saved
        assert!(output.contains("pop rbx"));
        assert!(output.contains("ret"));
    }

    #[test]
    fn process_file_fn_args_and_call() {
        let input = "\
fn a (arg1: i64, arg2: i64) {
    return 4, 10
}

fn main () {
    a(5, 20)
    ret0 = 60
    r0 = 0
    syscall
}
";
        let output = process_file(input);
        // fn a declaration
        assert!(output.contains("a:\n"));
        // return 4, 10 → mov rax, 4 + mov rdx, 10 + ret
        assert!(output.contains("mov rax, 4"));
        assert!(output.contains("mov rdx, 10"));
        // call a(5, 20) → mov rdi, 5 + mov rsi, 20 + call a
        assert!(output.contains("mov rdi, 5"));
        assert!(output.contains("mov rsi, 20"));
        assert!(output.contains("call a"));
    }

    // --- os.* syscalls ---

    #[test]
    fn os_exit() {
        assert_eq!(
            process_line("    os.exit(0)"),
            "    mov rax, 60\n    mov rdi, 0\n    syscall"
        );
    }

    #[test]
    fn os_write() {
        assert_eq!(
            process_line("    os.write(1, msg, msg_len)"),
            "    mov rax, 1\n    mov rdi, 1\n    mov rsi, msg\n    mov rdx, msg_len\n    syscall"
        );
    }

    #[test]
    fn os_read() {
        assert_eq!(
            process_line("    os.read(0, buf, 1024)"),
            "    mov rax, 0\n    mov rdi, 0\n    mov rsi, buf\n    mov rdx, 1024\n    syscall"
        );
    }

    #[test]
    fn os_exit_with_comment() {
        assert_eq!(
            process_line("    os.exit(0) // done"),
            "    mov rax, 60\n    mov rdi, 0\n    syscall ; done"
        );
    }

    #[test]
    fn os_unknown_not_matched() {
        // Unknown syscall name passes through as-is.
        assert_eq!(process_line("os.foobar(1)"), "os.foobar(1)");
    }

    #[test]
    fn process_file_with_os_calls() {
        let input = "\
use 'format.inc'

msg str 'Hello, World!'
msg_len = $ - msg

fn main () {
    os.write(1, msg, msg_len)
    os.exit(0)
}
";
        let output = process_file(input);
        // write syscall
        assert!(output.contains("mov rax, 1\n"));
        assert!(output.contains("mov rdi, 1\n"));
        assert!(output.contains("mov rsi, msg\n"));
        assert!(output.contains("mov rdx, msg_len\n"));
        // exit syscall
        assert!(output.contains("mov rax, 60\n"));
        assert!(output.contains("mov rdi, 0\n"));
        // Two `syscall` instructions.
        assert_eq!(output.matches("syscall").count(), 2);
    }

    #[test]
    fn process_file_address_of_in_call() {
        let input = "\
fn main () {
    print(1, &msg, msg_len)
    os.exit(0)
}

fn print (fd: i64, buf: &str, len: i64) {
    os.write(fd, buf, len)
    return
}
";
        let output = process_file(input);
        // `&msg` in call → `r0 = &msg` → `mov rdi, msg` (& stripped)
        // but r0 is first arg (fd=1), r1 is second (&msg)
        assert!(output.contains("mov rdi, 1\n"));
        assert!(output.contains("mov rsi, msg\n"));  // & stripped
        assert!(output.contains("mov rdx, msg_len\n"));
        assert!(output.contains("call print\n"));
    }

    // --- let declarations ---

    #[test]
    fn parse_let_basic() {
        let r = parse_let_decl("let x: i64 = 42");
        assert_eq!(r, Some(("x".into(), "i64".into(), "42".into())));
    }

    #[test]
    fn parse_let_str() {
        let r = parse_let_decl("let msg: str = \"Hello\"");
        assert_eq!(r, Some(("msg".into(), "str".into(), "\"Hello\"".into())));
    }

    #[test]
    fn parse_let_pointer_type() {
        let r = parse_let_decl("let buf: &str = &data");
        assert_eq!(r, Some(("buf".into(), "&str".into(), "&data".into())));
    }

    #[test]
    fn parse_let_not_let() {
        assert_eq!(parse_let_decl("msg str 'Hello'"), None);
        assert_eq!(parse_let_decl("r0 = 5"), None);
    }

    #[test]
    fn double_quotes_to_single() {
        assert_eq!(double_to_single_quotes("\"Hello\""), "'Hello'");
        assert_eq!(double_to_single_quotes("42"), "42");
        assert_eq!(double_to_single_quotes("'already'"), "'already'");
    }

    #[test]
    fn let_global_str() {
        let input = "\
let msg: str = \"Hello, World!\"
";
        let output = process_file(input);
        assert!(output.contains("msg db 'Hello, World!'\n"));
    }

    #[test]
    fn let_global_i64() {
        let input = "\
let count: i64 = 10
";
        let output = process_file(input);
        assert!(output.contains("count dq 10\n"));
    }

    #[test]
    fn let_global_u8() {
        let input = "\
let flag: u8 = 1
";
        let output = process_file(input);
        assert!(output.contains("flag db 1\n"));
    }

    #[test]
    fn let_global_with_comment() {
        let input = "\
let msg: str = \"Hi\" // greeting
";
        let output = process_file(input);
        assert!(output.contains("msg db 'Hi' ; greeting\n"));
    }

    #[test]
    fn let_fn_i64() {
        let input = "\
fn main () {
    let x: i64 = 42
    os.exit(0)
}
";
        let output = process_file(input);
        // x → l1 → r8
        assert!(output.contains("mov r8, 42\n"));
    }

    #[test]
    fn let_fn_multiple_locals() {
        let input = "\
fn main () {
    let a: i64 = 1
    let b: i64 = 2
    let c: i64 = 3
    os.exit(0)
}
";
        let output = process_file(input);
        // a→l1→r8, b→l2→r9, c→l3→r10
        assert!(output.contains("mov r8, 1\n"));
        assert!(output.contains("mov r9, 2\n"));
        assert!(output.contains("mov r10, 3\n"));
    }

    #[test]
    fn let_fn_use_local_after_decl() {
        let input = "\
fn main () {
    let x: i64 = 42
    ret0 = x
    os.exit(ret0)
}
";
        let output = process_file(input);
        // x → l1 → r8
        assert!(output.contains("mov r8, 42\n"));
        // ret0 = x → after renaming x→l1: ret0 = l1 → mov rax, r8
        assert!(output.contains("mov rax, r8\n"));
    }

    #[test]
    fn let_fn_str_emits_global_buffer() {
        let input = "\
fn main () {
    let greeting: str = \"Hi there\"
    os.exit(0)
}
";
        let output = process_file(input);
        // String buffer in data segment
        assert!(output.contains("greeting db 'Hi there'\n"));
        // Pointer in register (l1→r8): mov r8, greeting
        assert!(output.contains("mov r8, greeting\n"));
    }

    #[test]
    fn let_fn_local_with_arg() {
        // Local vars coexist with function args.
        let input = "\
fn calc (n: i64) {
    let result: i64 = 0
    add result, n
    return result
}
";
        let output = process_file(input);
        // n → rbx (callee-saved), result → l1 → r8 (local var)
        assert!(output.contains("push rbx\n"));
        assert!(output.contains("mov rbx, rdi\n"));
        assert!(output.contains("mov r8, 0\n"));
        // `add result, n` → `add r8, rbx`
        assert!(output.contains("add r8, rbx\n"));
        // return result → mov rax, r8 + pop rbx + ret
        assert!(output.contains("mov rax, r8\n"));
        assert!(output.contains("pop rbx\n"));
        assert!(output.contains("ret"));
    }

    #[test]
    fn let_fn_fourth_local_uses_l0() {
        let input = "\
fn main () {
    let a: i64 = 1
    let b: i64 = 2
    let c: i64 = 3
    let d: i64 = 4
    os.exit(0)
}
";
        let output = process_file(input);
        // a→l1→r8, b→l2→r9, c→l3→r10, d→l0→r11
        assert!(output.contains("mov r8, 1\n"));
        assert!(output.contains("mov r9, 2\n"));
        assert!(output.contains("mov r10, 3\n"));
        assert!(output.contains("mov r11, 4\n"));
    }

    #[test]
    fn let_fn_overflow_to_stack_placeholder() {
        let input = "\
fn main () {
    let a: i64 = 1
    let b: i64 = 2
    let c: i64 = 3
    let d: i64 = 4
    let e: i64 = 5
    os.exit(0)
}
";
        let output = process_file(input);
        // 5th local exceeds register pool → stack placeholder
        assert!(output.contains("; TODO: stack allocation for 'e'"));
    }

    #[test]
    fn let_mixed_old_and_new_syntax() {
        // Old syntax (without `let`) and new `let` syntax coexist.
        let input = "\
msg str 'Direct'
let greeting: str = \"Via let\"
";
        let output = process_file(input);
        assert!(output.contains("msg db 'Direct'\n"));
        assert!(output.contains("greeting db 'Via let'\n"));
    }

    #[test]
    fn let_global_fasm_constant_coexist() {
        // `let` and plain fasm constants coexist.
        let input = "\
let msg: str = \"Hello\"
msg_len = $ - msg
";
        let output = process_file(input);
        assert!(output.contains("msg db 'Hello'\n"));
        assert!(output.contains("msg_len = $ - msg\n"));
    }

    #[test]
    fn process_file_hello_with_let() {
        let input = "\
use 'format.inc'

let msg: str = \"Hello, World!\"
let msg_len: u64 = msg.len()

fn main () {
    print(1, &msg, msg_len)
    os.exit(0)
}

fn print (fd: i64, buf: &str, len: i64) {
    os.write(fd, buf, len)
    return
}
";
        let output = process_file(input);
        assert!(output.starts_with("include 'format.inc'\n"));
        assert!(output.contains("msg db 'Hello, World!'\n"));
        assert!(output.contains("msg_len = $ - msg\n"));
        assert!(output.contains("mov rdi, 1\n"));
        assert!(output.contains("mov rsi, msg\n"));
        assert!(output.contains("mov rdx, msg_len\n"));
        assert!(output.contains("call print\n"));
    }

    // --- .len() method ---

    #[test]
    fn parse_len_method_basic() {
        assert_eq!(parse_len_method("msg.len()"), Some("msg"));
        assert_eq!(parse_len_method("  buf.len()  "), Some("buf"));
        assert_eq!(parse_len_method("42"), None);
        assert_eq!(parse_len_method(".len()"), None);
    }

    #[test]
    fn let_global_len() {
        let input = "\
let msg: str = \"Hello\"
let msg_len: u64 = msg.len()
";
        let output = process_file(input);
        assert!(output.contains("msg db 'Hello'\n"));
        assert!(output.contains("msg_len = $ - msg\n"));
    }

    #[test]
    fn let_global_len_with_comment() {
        let input = "\
let data: str = \"abc\"
let data_len: u64 = data.len() // size
";
        let output = process_file(input);
        assert!(output.contains("data_len = $ - data ; size\n"));
    }

    #[test]
    fn let_fn_len_emits_data_constant() {
        // `.len()` inside a function emits the constant in the data
        // segment and does NOT allocate a register.
        let input = "\
fn main () {
    let msg: str = \"Hi\"
    let msg_len: u64 = msg.len()
    os.write(1, &msg, msg_len)
    os.exit(0)
}
";
        let output = process_file(input);
        // Data segment: buffer + constant side by side.
        assert!(output.contains("msg db 'Hi'\n"));
        assert!(output.contains("msg_len = $ - msg\n"));
        // msg → l1 → r8 (pointer register).
        assert!(output.contains("mov r8, msg\n"));
        // os.write(1, &msg, msg_len):
        //   after rename: os.write(1, &l1, msg_len)
        //   → ret0=1, r0=1, r1=&l1→l1, ret1=msg_len
        //   → mov rax,1 / mov rdi,1 / mov rsi,r8 / mov rdx,msg_len / syscall
        assert!(output.contains("mov rdx, msg_len\n"));
        // msg_len must NOT become a register (r9, r8, etc.).
        assert!(!output.contains("$ - r8"));
        assert!(!output.contains("$ - r9"));
    }

    #[test]
    fn let_fn_full_hello_world() {
        // The user's exact example.
        let input = "\
use 'format.inc'

fn main () {
    let msg: str = \"Hello, World!\"
    let msg_len: u64 = msg.len()

    print(1, &msg, msg_len)
    os.exit(0)
}

fn print (fd: i64, buf: &str, len: i64) {
    os.write(fd, buf, len)
    return
}
";
        let output = process_file(input);
        // Data segment
        assert!(output.contains("msg db 'Hello, World!'\n"));
        assert!(output.contains("msg_len = $ - msg\n"));
        // Code segment — no `$ - r8` nonsense
        assert!(!output.contains("$ - r8"));
        // print call: 1, pointer to msg (r8), msg_len (constant)
        assert!(output.contains("call print\n"));
        assert!(output.contains("mov rdx, msg_len\n"));
    }

    // ─── Struct tests ───

    #[test]
    fn parse_struct_open_basic() {
        assert_eq!(parse_struct_open("struct Foo {"), Some("Foo".to_string()));
        assert_eq!(parse_struct_open("  struct Bar  {"), Some("Bar".to_string()));
        assert_eq!(parse_struct_open("struct MyStruct {"), Some("MyStruct".to_string()));
        assert_eq!(parse_struct_open("fn main () {"), None);
        assert_eq!(parse_struct_open("struct {"), None); // no name
    }

    #[test]
    fn parse_struct_field_basic() {
        let f = parse_struct_field("    num: i64").unwrap();
        assert_eq!(f.name, "num");
        assert_eq!(f.ty, "i64");

        let f = parse_struct_field("ptr: &str").unwrap();
        assert_eq!(f.name, "ptr");
        assert_eq!(f.ty, "&str");

        let f = parse_struct_field("flag: u8").unwrap();
        assert_eq!(f.name, "flag");
        assert_eq!(f.ty, "u8");

        // Unknown type → None
        assert!(parse_struct_field("x: float").is_none());
    }

    #[test]
    fn struct_def_to_fasm() {
        let sd = StructDef {
            name: "Point".to_string(),
            fields: vec![
                StructField { name: "x".to_string(), ty: "i64".to_string() },
                StructField { name: "y".to_string(), ty: "i64".to_string() },
            ],
        };
        let fasm = sd.to_fasm();
        assert!(fasm.contains("struc Point\n"));
        assert!(fasm.contains("    label .\n"));
        assert!(fasm.contains("    .x dq ?\n"));
        assert!(fasm.contains("    .y dq ?\n"));
        assert!(fasm.contains("end struc\n"));
    }

    #[test]
    fn struct_definition_emitted() {
        let input = "\
struct HelloStruct {
    num_field: i64
    string_field: &str
}
";
        let output = process_file(input);
        assert!(output.contains("struc HelloStruct\n"));
        assert!(output.contains("    label .\n"));
        assert!(output.contains("    .num_field dq ?\n"));
        assert!(output.contains("    .string_field dq ?\n"));
        assert!(output.contains("end struc\n"));
    }

    #[test]
    fn struct_with_all_types() {
        let input = "\
struct Mixed {
    a: u8
    b: i16
    c: u32
    d: i64
    e: &str
}
";
        let output = process_file(input);
        assert!(output.contains("    .a db ?\n"));
        assert!(output.contains("    .b dw ?\n"));
        assert!(output.contains("    .c dd ?\n"));
        assert!(output.contains("    .d dq ?\n"));
        assert!(output.contains("    .e dq ?\n"));
    }

    #[test]
    fn struct_with_comment_in_field() {
        let input = "\
struct Foo {
    x: i64 // the x value
    y: i64
}
";
        let output = process_file(input);
        // Comments in field definitions are stripped; the struc emits clean fields.
        assert!(output.contains("    .x dq ?\n"));
        assert!(output.contains("    .y dq ?\n"));
    }

    #[test]
    fn struct_instantiation_global() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

let origin: Point
";
        let output = process_file(input);
        // Struct definition present
        assert!(output.contains("struc Point\n"));
        // Instantiation in data segment
        assert!(output.contains("origin Point\n"));
    }

    #[test]
    fn struct_instantiation_in_function() {
        let input = "\
struct Pair {
    a: i64
    b: i64
}

fn main () {
    let p: Pair
}
";
        let output = process_file(input);
        // Struct goes to data segment even when declared in a function.
        assert!(output.contains("p Pair\n"));
        // Struct definition
        assert!(output.contains("struc Pair\n"));
    }

    #[test]
    fn struct_before_data_segment() {
        // Struct definitions appear between format and data segment.
        let input = "\
let x: i64 = 42

struct Foo {
    val: i32
}
";
        let output = process_file(input);
        let struc_pos = output.find("struc Foo").unwrap();
        let segment_pos = output.find("segment readable writeable").unwrap();
        assert!(struc_pos < segment_pos,
                "struc definition must come before data segment");
    }

    #[test]
    fn struct_full_example() {
        let input = "\
use 'format.inc'

struct HelloStruct {
    num_field: i64
    string_field: &str
}

let msg: str = \"Hello\"

fn main () {
    let hs: HelloStruct
    os.exit(0)
}
";
        let output = process_file(input);
        // include
        assert!(output.contains("include 'format.inc'\n"));
        // struct def between format and segment
        assert!(output.contains("struc HelloStruct\n"));
        assert!(output.contains("    .num_field dq ?\n"));
        assert!(output.contains("    .string_field dq ?\n"));
        // data
        assert!(output.contains("msg db 'Hello'\n"));
        assert!(output.contains("hs HelloStruct\n"));
        // code
        assert!(output.contains("entry _start\n"));
    }

    // ─── Struct init with values ───

    #[test]
    fn struct_init_with_numeric_value() {
        let input = "\
struct Foo {
    x: i64
}

fn main () {
    let f: Foo {
        x: 42
    }
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("f Foo\n"));
        assert!(output.contains("mov qword [f.x], 42\n"));
    }

    #[test]
    fn struct_init_with_address_of() {
        let input = "\
struct Foo {
    ptr: &str
}

fn main () {
    let msg: str = \"Hello\"
    let f: Foo {
        ptr: &msg
    }
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("msg db 'Hello'\n"));
        assert!(output.contains("f Foo\n"));
        // msg is a local → l1 → r8; &msg → r8 (stripped &, resolved through locals).
        assert!(output.contains("mov qword [f.ptr], r8\n"));
    }

    #[test]
    fn struct_init_with_len() {
        let input = "\
struct Foo {
    size: i64
}

fn main () {
    let msg: str = \"Hi\"
    let f: Foo {
        size: msg.len()
    }
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("msg db 'Hi'\n"));
        // .len() should create a constant after msg data line.
        assert!(output.contains("__msg_len = $ - msg\n"));
        assert!(output.contains("mov qword [f.size], __msg_len\n"));
    }

    #[test]
    fn struct_init_anonymous_string() {
        let input = "\
struct Foo {
    ptr: &str
}

fn main () {
    let f: Foo {
        ptr: &\"HI\"
    }
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("__anon_str_0 db 'HI'\n"));
        assert!(output.contains("mov qword [f.ptr], __anon_str_0\n"));
    }

    #[test]
    fn struct_init_multiple_fields() {
        let input = "\
struct HelloStruct {
    num_field: i64
    string_field: &str
}

fn main () {
    let msg: str = \"Hello, World!\"
    let hs: HelloStruct {
        num_field: msg.len()
        string_field: &msg
    }
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("hs HelloStruct\n"));
        assert!(output.contains("__msg_len = $ - msg\n"));
        assert!(output.contains("mov qword [hs.num_field], __msg_len\n"));
        // msg → l1 → r8
        assert!(output.contains("mov qword [hs.string_field], r8\n"));
    }

    #[test]
    fn struct_init_two_instances() {
        let input = "\
struct Pair {
    a: i64
    b: i64
}

fn main () {
    let p1: Pair {
        a: 1
        b: 2
    }
    let p2: Pair {
        a: 3
        b: 4
    }
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("p1 Pair\n"));
        assert!(output.contains("p2 Pair\n"));
        assert!(output.contains("mov qword [p1.a], 1\n"));
        assert!(output.contains("mov qword [p1.b], 2\n"));
        assert!(output.contains("mov qword [p2.a], 3\n"));
        assert!(output.contains("mov qword [p2.b], 4\n"));
    }

    #[test]
    fn struct_init_anon_string_counter() {
        let input = "\
struct S {
    p: &str
}

fn main () {
    let a: S {
        p: &\"AA\"
    }
    let b: S {
        p: &\"BB\"
    }
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("__anon_str_0 db 'AA'\n"));
        assert!(output.contains("__anon_str_1 db 'BB'\n"));
    }

    // ─── Struct field access in functions ───

    #[test]
    fn struct_field_offset_calculation() {
        let sd = StructDef {
            name: "Foo".to_string(),
            fields: vec![
                StructField { name: "a".to_string(), ty: "i64".to_string() },
                StructField { name: "b".to_string(), ty: "i64".to_string() },
                StructField { name: "c".to_string(), ty: "i32".to_string() },
            ],
        };
        assert_eq!(sd.field_offset("a"), Some(0));
        assert_eq!(sd.field_offset("b"), Some(8));
        assert_eq!(sd.field_offset("c"), Some(16));
        assert_eq!(sd.field_offset("unknown"), None);
    }

    #[test]
    fn word_replace_basic() {
        assert_eq!(word_replace("hello world", "hello", "hi"), "hi world");
        assert_eq!(word_replace("ahello", "hello", "hi"), "ahello");
        assert_eq!(word_replace("x + y", "x", "[r0]"), "[r0] + y");
    }

    #[test]
    fn utf8_comment_survives_rename() {
        // Cyrillic comment should not cause a panic.
        let input = "    r0 = 1 // Строковые данные";
        let result = rename_registers(input);
        assert!(result.contains("rdi"));
        assert!(result.contains("Строковые"));
    }

    #[test]
    fn utf8_in_process_file() {
        let input = "fn main() {\n    // Привет мир\n    r0 = 42\n}";
        let output = process_file(input);
        assert!(output.contains("Привет мир"));
        assert!(output.contains("mov rdi, 42"));
    }

    #[test]
    fn struct_field_replacement_in_fn() {
        let input = "\
struct HelloStruct {
    num_field: i64
    string_field: &str
}

fn print (fd: i64, hs: &HelloStruct) {
    os.write(fd, string_field, num_field)
    return
}
";
        let output = process_file(input);
        // hs → r1 → rsi
        // num_field (offset 0) → [r1] → [rsi]
        // string_field (offset 8) → [r1 + 8] → [rsi + 8]
        // After reordering to avoid clobbering:
        //   rdx = [rsi] must come BEFORE rsi = [rsi + 8]
        assert!(output.contains("mov rdx, [rsi]\n"));
        assert!(output.contains("mov rsi, [rsi + 8]\n"));
        // rdx line should come before rsi line in output.
        let rdx_pos = output.find("mov rdx, [rsi]").unwrap();
        let rsi_pos = output.find("mov rsi, [rsi + 8]").unwrap();
        assert!(rdx_pos < rsi_pos, "rdx must be loaded before rsi is clobbered");
    }

    #[test]
    fn struct_field_no_replacement_outside_fn() {
        let input = "\
struct Foo {
    x: i64
}

fn bar (n: i64) {
    ret0 = n
    return
}
";
        let output = process_file(input);
        // No struct params in fn bar, so `x` should not be replaced.
        assert!(!output.contains("[rdi]"));
    }

    // ─── Full user example ───

    #[test]
    fn full_user_example() {
        let input = "\
use 'format.inc'

struct HelloStruct {
    num_field: i64
    string_field: &str
}

fn main () {
    let msg: str = \"Hello, World!\"

    let hs: HelloStruct {
        num_field: msg.len()
        string_field: &msg
    }

    let hs_2: HelloStruct {
        num_field: 2
        string_field: &\"HI\"
    }

    print(1, &hs)
    print(1, &hs_2)
    os.exit(0)
}

fn print (fd: i64, hs: &HelloStruct) {
    os.write(fd, string_field, num_field)
    return
}
";
        let output = process_file(input);

        // Struct definition
        assert!(output.contains("struc HelloStruct\n"));
        assert!(output.contains("    .num_field dq ?\n"));
        assert!(output.contains("    .string_field dq ?\n"));

        // Data segment
        assert!(output.contains("msg db 'Hello, World!'\n"));
        assert!(output.contains("hs HelloStruct\n"));
        assert!(output.contains("hs_2 HelloStruct\n"));
        assert!(output.contains("__anon_str_0 db 'HI'\n"));

        // hs initialization
        assert!(output.contains("mov qword [hs.num_field], __msg_len\n"));

        // hs_2 initialization
        assert!(output.contains("mov qword [hs_2.num_field], 2\n"));
        assert!(output.contains("mov qword [hs_2.string_field], __anon_str_0\n"));

        // print function: field access via pointer
        // num_field at offset 0 → [rsi], string_field at offset 8 → [rsi + 8]
        // After clobber reordering: rdx=[rsi] before rsi=[rsi+8]
        assert!(output.contains("mov rdx, [rsi]\n"));
        assert!(output.contains("mov rsi, [rsi + 8]\n"));

        // print calls
        assert!(output.contains("call print\n"));

        // No `//` in output
        assert!(!output.contains("//"));
    }

    // ─── Reorder assignments ───

    #[test]
    fn reorder_no_conflict() {
        let mut assigns = vec![
            ("r0".to_string(), "1".to_string()),
            ("r1".to_string(), "2".to_string()),
        ];
        reorder_assignments(&mut assigns);
        assert_eq!(assigns[0].0, "r0");
        assert_eq!(assigns[1].0, "r1");
    }

    #[test]
    fn reorder_with_conflict() {
        // r1 = [r1 + 8], ret1 = [r1] → ret1 must come first.
        let mut assigns = vec![
            ("r1".to_string(), "[r1 + 8]".to_string()),
            ("ret1".to_string(), "[r1]".to_string()),
        ];
        reorder_assignments(&mut assigns);
        assert_eq!(assigns[0].0, "ret1");
        assert_eq!(assigns[1].0, "r1");
    }

    // ── Control flow tests ──

    #[test]
    fn parse_condition_basic() {
        assert_eq!(parse_condition("r0 == 5"), Some(("r0".into(), "==".into(), "5".into())));
        assert_eq!(parse_condition("r1 != r2"), Some(("r1".into(), "!=".into(), "r2".into())));
        assert_eq!(parse_condition("r0 >= 10"), Some(("r0".into(), ">=".into(), "10".into())));
        assert_eq!(parse_condition("r0 <= r1"), Some(("r0".into(), "<=".into(), "r1".into())));
        assert_eq!(parse_condition("r0 > 0"), Some(("r0".into(), ">".into(), "0".into())));
        assert_eq!(parse_condition("r0 < 100"), Some(("r0".into(), "<".into(), "100".into())));
    }

    #[test]
    fn parse_range_exclusive() {
        assert_eq!(parse_range("0..10"), Some(("0".into(), "10".into(), false)));
    }

    #[test]
    fn parse_range_inclusive() {
        assert_eq!(parse_range("0..=10"), Some(("0".into(), "10".into(), true)));
    }

    #[test]
    fn parse_range_with_vars() {
        assert_eq!(parse_range("r0..r1"), Some(("r0".into(), "r1".into(), false)));
    }

    #[test]
    fn jump_for_inverse_ops() {
        assert_eq!(jump_for_inverse("=="), "jne");
        assert_eq!(jump_for_inverse("!="), "je");
        assert_eq!(jump_for_inverse("<"), "jge");
        assert_eq!(jump_for_inverse(">"), "jle");
        assert_eq!(jump_for_inverse(">="), "jl");
        assert_eq!(jump_for_inverse("<="), "jg");
    }

    #[test]
    fn control_flow_loop_basic() {
        let input = r#"fn main() {
    loop {
        r0 = 1
        break
    }
}"#;
        let output = process_file(input);
        assert!(output.contains(".__loop_1:"), "should have loop start label");
        assert!(output.contains("jmp .__loop_end_2"), "break should jump to end");
        assert!(output.contains("jmp .__loop_1"), "loop end should jump back");
        assert!(output.contains(".__loop_end_2:"), "should have loop end label");
    }

    #[test]
    fn control_flow_loop_continue() {
        let input = r#"fn main() {
    loop {
        continue
    }
}"#;
        let output = process_file(input);
        // continue should have TWO jmp to loop start: one from continue, one from loop end
        assert!(output.contains("jmp .__loop_1"), "continue should jump to start");
    }

    #[test]
    fn control_flow_for_exclusive() {
        let input = r#"fn main() {
    for i in 0..10 {
        r0 = 1
    }
}"#;
        let output = process_file(input);
        assert!(output.contains("mov r8, 0") || output.contains("mov r9, 0") || output.contains("mov r10, 0") || output.contains("mov r11, 0") || output.contains("mov rcx, 0"), "should init counter: {}", output);
        assert!(output.contains("cmp"), "should compare counter");
        assert!(output.contains("jge .__for_end_"), "exclusive range uses jge");
        assert!(output.contains("inc"), "should increment counter");
    }

    #[test]
    fn control_flow_for_inclusive() {
        let input = r#"fn main() {
    for i in 0..=10 {
        r0 = 1
    }
}"#;
        let output = process_file(input);
        assert!(output.contains("jg .__for_end_"), "inclusive range uses jg: {}", output);
    }

    #[test]
    fn control_flow_if_basic() {
        let input = r#"fn main() {
    if r0 == 5 {
        r1 = 1
    }
}"#;
        let output = process_file(input);
        assert!(output.contains("cmp rdi, 5"), "should compare r0 (rdi) with 5: {}", output);
        assert!(output.contains("jne .__else_"), "== condition should use jne (inverse): {}", output);
    }

    #[test]
    fn control_flow_if_else() {
        let input = r#"fn main() {
    if r0 == 1 {
        r1 = 10
    } else {
        r1 = 20
    }
}"#;
        let output = process_file(input);
        assert!(output.contains("cmp rdi, 1"), "should compare: {}", output);
        assert!(output.contains("jne"), "should jump to else on !=: {}", output);
        assert!(output.contains("jmp .__if_end_"), "true branch should jump over else: {}", output);
    }

    #[test]
    fn control_flow_if_else_if_else() {
        let input = r#"fn main() {
    if r0 == 1 {
        r1 = 10
    } else if r0 == 2 {
        r1 = 20
    } else {
        r1 = 30
    }
}"#;
        let output = process_file(input);
        // Should have multiple compare instructions
        let cmp_count = output.matches("cmp rdi,").count();
        assert!(cmp_count >= 2, "should have at least 2 comparisons, got {}: {}", cmp_count, output);
    }

    #[test]
    fn control_flow_match_basic() {
        let input = r#"fn main() {
    match r0 {
        1 => {
            r1 = 10
        }
        2 => {
            r1 = 20
        }
        _ => {
            r1 = 0
        }
    }
}"#;
        let output = process_file(input);
        assert!(output.contains("cmp rdi, 1"), "should compare with first arm: {}", output);
        assert!(output.contains("cmp rdi, 2"), "should compare with second arm: {}", output);
        assert!(output.contains(".__match_end_"), "should have match end label: {}", output);
    }

    #[test]
    fn control_flow_nested_if_in_loop() {
        let input = r#"fn main() {
    loop {
        if r0 == 0 {
            break
        }
    }
}"#;
        let output = process_file(input);
        // break inside if inside loop should jump to loop's end
        assert!(output.contains(".__loop_1:"), "should have loop start: {}", output);
        assert!(output.contains(".__loop_end_2:"), "should have loop end: {}", output);
        // The break's jmp target should be the loop_end label
        assert!(output.contains("jmp .__loop_end_2"), "break should target loop end: {}", output);
    }

    #[test]
    fn inline_expr_addition() {
        let result = transform_inline_expr("    ", "rdi", "rsi + rdx");
        assert!(result.is_some());
        let code = result.unwrap();
        assert!(code.contains("mov rdi, rsi"));
        assert!(code.contains("add rdi, rdx"));
    }

    #[test]
    fn inline_expr_subtraction() {
        let result = transform_inline_expr("    ", "rdi", "rsi - 5");
        assert!(result.is_some());
        let code = result.unwrap();
        assert!(code.contains("mov rdi, rsi"));
        assert!(code.contains("sub rdi, 5"));
    }

    #[test]
    fn inline_expr_multiplication() {
        let result = transform_inline_expr("    ", "rdi", "rsi * 3");
        assert!(result.is_some());
        let code = result.unwrap();
        assert!(code.contains("mov rdi, rsi"), "should move lhs: {}", code);
        assert!(code.contains("imul rdi, 3"), "should multiply: {}", code);
    }

    #[test]
    fn inline_expr_division() {
        let result = transform_inline_expr("    ", "rdi", "rsi / rdx");
        assert!(result.is_some());
        let code = result.unwrap();
        assert!(code.contains("mov rax, rsi"));
        assert!(code.contains("xor rdx, rdx"));
        assert!(code.contains("idiv"));
        assert!(code.contains("mov rdi, rax"));
    }

    #[test]
    fn inline_expr_modulo() {
        let result = transform_inline_expr("    ", "rdi", "rsi % rdx");
        assert!(result.is_some());
        let code = result.unwrap();
        assert!(code.contains("idiv"));
        assert!(code.contains("mov rdi, rdx"), "modulo should return rdx");
    }

    #[test]
    fn inline_expr_shift_left() {
        let result = transform_inline_expr("    ", "rdi", "rsi << 3");
        assert!(result.is_some());
        let code = result.unwrap();
        assert!(code.contains("shl rdi, 3"));
    }

    #[test]
    fn inline_expr_bitwise_and() {
        let result = transform_inline_expr("    ", "rdi", "rsi & 0xFF");
        assert!(result.is_some());
        let code = result.unwrap();
        assert!(code.contains("and rdi, 0xFF"));
    }

    #[test]
    fn inline_expr_in_process_file() {
        let input = r#"fn main() {
    r0 = r1 + ret1
}"#;
        let output = process_file(input);
        assert!(output.contains("mov rdi, rsi"), "should move first operand: {}", output);
        assert!(output.contains("add rdi, rdx"), "should add second operand: {}", output);
    }

    #[test]
    fn control_flow_for_break() {
        let input = r#"fn main() {
    for i in 0..100 {
        if r0 == 0 {
            break
        }
    }
}"#;
        let output = process_file(input);
        // break should target the for loop's end label
        let has_break_to_for_end = output.contains("jmp .__for_end_");
        assert!(has_break_to_for_end, "break should jump to for_end label: {}", output);
    }

    #[test]
    fn control_flow_for_continue() {
        let input = r#"fn main() {
    for i in 0..10 {
        continue
    }
}"#;
        let output = process_file(input);
        // continue should increment counter and jump to for start
        assert!(output.contains("inc"), "continue should increment counter before jumping: {}", output);
        assert!(output.contains("jmp .__for_"), "continue should jump to for start: {}", output);
    }

    #[test]
    fn control_flow_if_truthiness() {
        let input = r#"fn main() {
    if r0 {
        r1 = 1
    }
}"#;
        let output = process_file(input);
        assert!(output.contains("test rdi, rdi"), "single value should use test: {}", output);
        assert!(output.contains("jz"), "should jump to else on zero: {}", output);
    }
}