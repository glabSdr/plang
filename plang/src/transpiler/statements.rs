//! Statements inside functions and ordinary lines.
//!
//! Handles `panic`, `++`/`--`, compound assignments and arithmetic expressions.
//! Everything else goes through method call rewriting and `classify_line`.

use super::{strip_semicolons, RenameMap, Transpiler};
use crate::lowering::assignment::{transform_compound_assignment, transform_increment};
use crate::lowering::calls::transform_panic;
use crate::lowering::classify::{classify_line, LineKind};
use crate::lowering::expressions::{is_noop_mov, transform_inline_expr};
use crate::registers::{is_custom_register, rename_registers};
use crate::structs::method_calls::transform_method_call;
use crate::text::split_comment;

/// Operators that `transform_compound_assignment` understands.
const COMPOUND_OPERATORS: &[&str] = &["+=", "-=", "*=", "&=", "|=", "^="];

impl Transpiler<'_> {
    /// Handle a statement inside a function. `code` is the line with names already
    /// resolved and without its comment. Returns false if no special form matches.
    pub(super) fn handle_statement(
        &mut self,
        line: &str,
        code: &str,
        indent: &str,
        rename_map: &RenameMap,
    ) -> bool {
        // ── `panic("msg")` built-in ──
        if code.starts_with("panic(") && code.ends_with(')') {
            let resolved = self.resolve_names(line, rename_map);
            if let Some((panic_code, panic_data)) = transform_panic(&resolved, &mut self.shared.anon_str_counter) {
                self.data_lines.push(panic_data);
                self.code_lines.extend(panic_code);
                return true;
            }
        }

        // ── `var++` / `var--` ──
        if code.ends_with("++") || code.ends_with("--") {
            let resolved = self.resolve_names(line, rename_map);
            if let Some(inc_code) = transform_increment(&resolved) {
                self.code_lines.push(rename_registers(&inc_code));
                return true;
            }
        }

        // ── Compound assignments: `a += b`, `[mem] -= c`, etc. ──
        if COMPOUND_OPERATORS.iter().any(|op| code.contains(op)) {
            let resolved = self.resolve_names(line, rename_map);
            if let Some(compound_code) = transform_compound_assignment(&resolved) {
                self.code_lines.push(rename_registers(&compound_code));
                return true;
            }
        }

        self.handle_inline_expression(code, indent)
    }

    /// Handle an assignment with an arithmetic expression: `dest = a + b`.
    fn handle_inline_expression(&mut self, code: &str, indent: &str) -> bool {
        if code.contains("==") {
            return false;
        }
        let Some((lhs, rhs)) = code.split_once('=') else {
            return false;
        };
        let (lhs, rhs) = (lhs.trim(), rhs.trim());
        if !is_custom_register(lhs) || rhs.is_empty() {
            return false;
        }
        let Some(expr_code) = transform_inline_expr(indent, &rename_registers(lhs), &rename_registers(rhs)) else {
            return false;
        };
        for sub in expr_code.split('\n') {
            if !sub.trim().is_empty() && !is_noop_mov(sub) {
                self.code_lines.push(sub.to_string());
            }
        }
        true
    }

    /// Default path: rewrite method calls, resolve names and classify the line.
    pub(super) fn handle_ordinary_line(&mut self, line: &str, rename_map: &RenameMap) {
        // Method calls must be rewritten before renaming so that the var_types lookup
        // works with original names.
        let line = self.rewrite_method_call(line);
        // Trailing semicolons come from C-style included sources.
        let resolved = self.resolve_names(strip_semicolons(&line), rename_map);

        match classify_line(&resolved) {
            LineKind::Use(inc) => self.handle_use(&inc),
            LineKind::Dropped => {} // silently removed
            LineKind::FnOpen { header, comment, arg_map, struct_params } => {
                self.open_function(header, comment, arg_map, struct_params);
            }
            LineKind::FnClose => self.close_function(),
            LineKind::Normal(transformed) => self.push_ordinary_output(transformed),
        }
    }

    /// `x.method(args)` → `StructName_method(&x, args)`; other lines are unchanged.
    fn rewrite_method_call(&self, line: &str) -> String {
        let (code, comment) = split_comment(line);
        match transform_method_call(code, |object| self.object_type(object), &self.shared.method_map) {
            Some(call) if comment.is_empty() => call,
            Some(call) => format!("{} //{}", call, comment),
            None => line.to_string(),
        }
    }

    /// Add a translated line to the code or data segment.
    ///
    /// Multi-line expansions (syscall, return, call with args) may contain embedded
    /// newlines. They are split, and empty lines from noop elimination are dropped.
    fn push_ordinary_output(&mut self, transformed: String) {
        let target = if self.in_function { &mut self.code_lines } else { &mut self.data_lines };
        if transformed.contains('\n') {
            target.extend(transformed.split('\n').filter(|sub| !sub.trim().is_empty()).map(str::to_string));
        } else {
            target.push(transformed);
        }
    }
}
