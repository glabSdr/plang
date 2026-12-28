//! Low-level text helpers with no knowledge of plang semantics.
//!
//! Identifier and word-boundary checks, whole-word search and replace, searching
//! outside of `[]` brackets, and splitting a source line into code and comment.

/// Returns true if `c` can be part of an identifier (letter, digit, underscore).
pub fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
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

/// Returns true if the word at `start` follows a dot, as the field in `object.field`.
/// The end of a range, `0..count`, does not count.
pub fn is_after_dot(line: &str, start: usize) -> bool {
    line[..start].ends_with('.') && !line[..start].ends_with("..")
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
    let mut copied = 0;
    for (start, _) in line.match_indices(from) {
        let end = start + from.len();
        if is_word_boundary(line, start, end) {
            result.push_str(&line[copied..start]);
            result.push_str(to);
            copied = end;
        }
    }
    result.push_str(&line[copied..]);
    result
}

/// Replace the words of a line that stand outside quotes. `replacement` gets a word and
/// its position and returns the new text, or `None` to keep the word.
pub fn replace_words<'a>(line: &str, replacement: impl Fn(&str, usize) -> Option<&'a str>) -> String {
    let mut result = String::with_capacity(line.len());
    let mut quote: Option<char> = None;
    let mut pos = 0;
    while let Some(ch) = line[pos..].chars().next() {
        let is_word = quote.is_none() && is_ident(ch);
        let length = if is_word {
            line[pos..].find(|c| !is_ident(c)).unwrap_or(line.len() - pos)
        } else {
            ch.len_utf8()
        };
        let text = &line[pos..pos + length];
        match quote {
            Some(open) if ch == open => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            _ => {}
        }
        let new_text = if is_word { replacement(text, pos) } else { None };
        result.push_str(new_text.unwrap_or(text));
        pos += length;
    }
    result
}

/// Returns true if the byte at `pos` stands inside a quoted text.
pub fn is_quoted(line: &str, pos: usize) -> bool {
    let mut quote: Option<char> = None;
    for ch in line[..pos].chars() {
        match quote {
            Some(open) if ch == open => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            _ => {}
        }
    }
    quote.is_some()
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
