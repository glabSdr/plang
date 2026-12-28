//! Unit tests, grouped by language feature.
//!
//! The imports below are shared: every test file starts with `use super::*`.

mod arrays;
mod assignment;
mod call_arguments;
mod calls;
mod control_flow;
mod data_types;
mod destructors;
mod function_arguments;
mod functions;
mod impls;
mod includes;
mod let_declarations;
mod new_instances;
mod registers;
mod reorder;
mod returns;
mod string_length;
mod struct_fields;
mod struct_init;
mod structs;
mod syscalls;
mod user_example;
mod whole_file;


use crate::data::{double_to_single_quotes, emit_array_data, parse_array_init};
use crate::lowering::assignment::reorder_assignments;
use crate::lowering::classify::{LineKind, classify_line};
use crate::lowering::conditions::{jump_for_inverse, parse_condition, parse_range};
use crate::lowering::declarations::{parse_len_method, parse_let_decl};
use crate::lowering::expressions::transform_inline_expr;
use crate::registers::rename_registers;
use crate::structs::definitions::{StructDef, StructField, parse_struct_field, parse_struct_open};
use crate::text::word_replace;
use crate::transpiler::output::{process_file, process_file_with_base};
use crate::types::{parse_array_type, struct_field_directive};

/// Legacy single-line API used by unit tests.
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
