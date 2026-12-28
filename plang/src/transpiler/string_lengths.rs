//! Length constants for string data.
//!
//! For a string `name` the constant `__name_len = $ - name` must directly follow the
//! string, because `$` is the current address. This module inserts such lines.

use std::collections::HashSet;

use super::Transpiler;

/// Make sure `__source_len` exists right after the data line of `source`.
/// Returns the name of the constant.
pub(super) fn insert_length_constant(data_lines: &mut Vec<String>, source: &str) -> String {
    let const_name = format!("__{}_len", source);
    let const_line = format!("{} = $ - {}", const_name, source);
    if data_lines.iter().any(|l| l.trim() == const_line.trim()) {
        return const_name;
    }

    let source_prefix = format!("{} ", source);
    let source_pos = data_lines.iter().position(|l| {
        let t = l.trim();
        t.starts_with(&source_prefix)
            && [" db ", " dq ", " dd ", " dw "].iter().any(|d| t.contains(d))
    });
    match source_pos {
        Some(pos) => {
            // Skip constants that already follow the string.
            let mut insert_pos = pos + 1;
            while insert_pos < data_lines.len() && data_lines[insert_pos].contains("= $ - ") {
                insert_pos += 1;
            }
            data_lines.insert(insert_pos, const_line);
        }
        None => data_lines.push(const_line),
    }
    const_name
}

impl Transpiler<'_> {
    /// Auto-generate `__name_len = $ - name` + null terminator for string data labels
    /// that don't already have a length constant. Insert right after the string line
    /// so `$ - name` measures just the string bytes.
    pub(super) fn append_missing_string_lengths(&mut self) {
        // Collect existing len constants to avoid duplicates.
        let existing_lens: HashSet<String> = self.data_lines.iter()
            .filter_map(|dl| {
                let t = dl.trim();
                if t.contains("= $ - ") {
                    t.split('=').next().map(|n| n.trim().to_string())
                } else {
                    None
                }
            })
            .collect();

        // Find all string data labels that need auto-generated len constants.
        // We need to insert after the matching line, so collect (index, label, len_name).
        let mut insertions: Vec<(usize, String, String)> = Vec::new();
        for (idx, dl) in self.data_lines.iter().enumerate() {
            let t = dl.trim();
            if let Some(space) = t.find(char::is_whitespace) {
                let label = t[..space].trim();
                let after = t[space..].trim();
                if after.starts_with("db ") {
                    let len_name = format!("__{}_len", label);
                    if !existing_lens.contains(&len_name) && !existing_lens.contains(label) {
                        insertions.push((idx, label.to_string(), len_name));
                    }
                }
            }
        }

        // Insert in reverse order so indices stay valid.
        for (idx, label, len_name) in insertions.into_iter().rev() {
            self.data_lines.insert(idx + 1, format!("{} = $ - {}", len_name, label));
            self.data_lines.insert(idx + 2, "db 0".to_string()); // null terminator
        }
    }
}
