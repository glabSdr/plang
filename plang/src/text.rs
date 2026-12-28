//! Low-level text helpers with no knowledge of plang semantics.
//!
//! Identifier and word-boundary checks, whole-word search and replace, searching
//! outside of `[]` brackets, and splitting a source line into code and comment.

/// Returns true if `c` can be part of an identifier (letter, digit, underscore).
pub fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Byte-level word boundary check for ASCII identifiers in potentially UTF-8 text.
pub fn is_word_boundary_bytes(bytes: &[u8], start: usize, end: usize) -> bool {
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

/// Checks that the candidate match at `start..end` in `line` sits on word
/// boundaries — i.e. the character before `start` and after `end` (if any)
/// are NOT identifier characters.
pub fn is_word_boundary(line: &str, start: usize, end: usize) -> bool {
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

/// Find a whole-word occurrence of `keyword` in `code`, returning its byte
/// offset.  Skips matches inside identifiers.
pub fn find_keyword(code: &str, keyword: &str) -> Option<usize> {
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

/// Replace all whole-word occurrences of `from` with `to` in a line.
pub fn word_replace(line: &str, from: &str, to: &str) -> String {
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

/// Find a character in a string, skipping characters inside `[]` brackets.
pub fn find_outside_brackets(s: &str, needle: char) -> Option<usize> {
    let mut depth = 0i32;
    for (pos, ch) in s.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ if ch == needle && depth == 0 => return Some(pos),
            _ => {}
        }
    }
    None
}

/// Find a substring in a string, skipping matches inside `[]` brackets.
pub fn find_str_outside_brackets(s: &str, needle: &str) -> Option<usize> {
    let nlen = needle.len();
    if nlen == 0 || s.len() < nlen { return None; }
    let mut depth = 0i32;
    for (pos, ch) in s.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        if depth == 0 && s[pos..].starts_with(needle) {
            return Some(pos);
        }
    }
    None
}

/// Split at `separator`, but not inside quotes, `[]` or `()`.
pub fn split_outside_quotes(s: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for (pos, ch) in s.char_indices() {
        match quote {
            Some(open) => {
                if ch == open {
                    quote = None;
                }
            }
            None => match ch {
                '"' | '\'' => quote = Some(ch),
                '[' | '(' => depth += 1,
                ']' | ')' => depth -= 1,
                _ if ch == separator && depth == 0 => {
                    parts.push(&s[start..pos]);
                    start = pos + ch.len_utf8();
                }
                _ => {}
            },
        }
    }
    parts.push(&s[start..]);
    parts
}

/// Strip the inline comment from a line.
/// In .p source, comments start with `//`.
/// Returns (code_part, comment_body_after_marker).
/// `//` inside string literals (single or double quotes) is ignored.
pub fn split_comment(line: &str) -> (&str, &str) {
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
