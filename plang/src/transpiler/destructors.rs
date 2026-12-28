//! Destructors: `object.destroy(args)`.
//!
//! `destroy` is an ordinary method with a reserved name. When it returns, on every
//! path, the memory of the instance is filled with zeros. In the calling function the
//! name of the object must not be used after the call; this is checked until the end
//! of the block that contains the call.

use super::new_instances::error_line;
use super::Transpiler;
use crate::registers::CALLEE_SAVED_REGS;
use crate::structs::method_calls::parse_method_call_expr;
use crate::text::{is_ident, split_comment};
use crate::types::struct_field_directive_with_defines;

/// Reserved name of the destructor.
const DESTRUCTOR: &str = "destroy";

/// An object that was destroyed in the current function.
pub struct DestroyedObject {
    name: String,
    /// Number of open blocks at the call.
    depth: usize,
}

impl Transpiler<'_> {
    /// Check a line of a function for uses of destroyed objects, then for a call of a
    /// destructor. Runs before the line is translated.
    pub(super) fn track_destroyed_objects(&mut self, line: &str) {
        let (code, _) = split_comment(line);
        let code = code.trim().trim_end_matches(';');

        // The current block ends. Behind it, the call may not have been reached.
        let depth = self.control_stack.len();
        if code.starts_with('}') {
            self.destroyed_objects.retain(|object| object.depth < depth);
        }

        for object in &self.destroyed_objects {
            if mentions_name(code, &object.name) {
                self.code_lines.push(error_line(&format!("{} is used after {}.destroy", object.name, object.name)));
            }
        }

        let call = match code.strip_prefix("let ").and_then(|rest| rest.split_once('=')) {
            Some((_, value)) => value,
            None => code,
        };
        let Some((name, DESTRUCTOR, _)) = parse_method_call_expr(call) else {
            return;
        };
        let Some(struct_name) = self.object_type(name) else {
            return;
        };
        if !self.has_destructor(&struct_name) {
            self.code_lines.push(error_line(&format!("{} has no destructor destroy", struct_name)));
        }
        self.destroyed_objects.push(DestroyedObject { name: name.to_string(), depth });
    }

    fn has_destructor(&self, struct_name: &str) -> bool {
        self.shared.method_map.contains_key(&(struct_name.to_string(), DESTRUCTOR.to_string()))
    }

    /// At the end of a destructor, fill the instance with zeros. The returned values in
    /// `rax` and `rdx` are kept. Does nothing in other functions.
    pub(super) fn emit_instance_removal(&mut self) {
        let Some(struct_name) = self.current_fn_name.strip_suffix(DESTRUCTOR).and_then(|n| n.strip_suffix('_')) else {
            return;
        };
        if !self.has_destructor(struct_name) {
            return;
        }
        let Some(size) = self.instance_size(struct_name) else {
            let message = format!("{}: the size of the struct is unknown in its destructor", struct_name);
            self.code_lines.push(error_line(&message));
            return;
        };
        self.code_lines.extend([
            "    push rax".to_string(),
            // The instance is the first argument.
            format!("    mov rdi, {}", CALLEE_SAVED_REGS[0]),
            format!("    mov rcx, {}", size),
            "    xor rax, rax".to_string(),
            "    rep stosb".to_string(),
            "    pop rax".to_string(),
        ]);
    }

    /// Size of a struct in bytes, `None` if it or the length of an array is unknown.
    fn instance_size(&self, struct_name: &str) -> Option<usize> {
        let definition = self.shared.struct_defs.iter().find(|s| s.name == struct_name)?;
        definition
            .fields
            .iter()
            .map(|field| struct_field_directive_with_defines(&field.ty, &self.shared.defines).map(|(_, size)| size))
            .sum()
    }
}

/// Returns true if `name` stands in `code` as a word of its own: not in quotes and not
/// as a field or label after a dot.
fn mentions_name(code: &str, name: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut previous = ' ';
    for (pos, ch) in code.char_indices() {
        match quote {
            Some(open) => {
                if ch == open {
                    quote = None;
                }
            }
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None => {
                let starts_word = !is_ident(previous) && previous != '.';
                if starts_word
                    && code[pos..].strip_prefix(name).is_some_and(|rest| !rest.starts_with(is_ident))
                {
                    return true;
                }
            }
        }
        previous = ch;
    }
    false
}
