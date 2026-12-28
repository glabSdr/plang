//! Code generation for `let`.
//!
//! Structs, arrays and strings always live in the data segment; inside a function
//! they also get a register that points to them. Other local values are kept in
//! registers, global values become data lines.

use super::{indent_of, RenameMap, Transpiler};
use crate::data::{convert_array_init_value, double_to_single_quotes, emit_array_data, transform_data_types};
use crate::lowering::assignment::transform_assignment;
use crate::lowering::calls::transform_call;
use crate::lowering::declarations::{parse_len_method, parse_let_decl};
use crate::lowering::expressions::{is_noop_mov, transform_inline_expr};
use crate::registers::{rename_args, rename_registers};
use crate::structs::method_calls::parse_method_call_expr;
use crate::text::is_ident;
use crate::types::parse_array_type;

/// Registers that can hold a function argument when `.len()` is applied to it.
const ARGUMENT_REGISTERS: &[&str] = &[
    "rdi", "rsi", "rdx", "r10", "r8", "r9", "rbx", "rbp", "r12", "r13", "r14", "r15",
];

impl Transpiler<'_> {
    /// Handle a `let` line. `raw_code` is the line without comment and semicolons,
    /// with original names. Returns false if the line is not a declaration.
    pub(super) fn handle_let(
        &mut self,
        line: &str,
        raw_code: &str,
        raw_comment: &str,
        rename_map: &RenameMap,
    ) -> bool {
        let raw_trimmed = raw_code.trim();
        if !raw_trimmed.starts_with("let ") {
            return false;
        }
        if self.open_struct_literal(raw_trimmed) || self.let_untyped_call(line, raw_trimmed, rename_map) {
            return true;
        }

        let Some((name, var_type, raw_value)) = parse_let_decl(raw_code) else {
            return false;
        };
        let comment_suffix = if raw_comment.is_empty() {
            String::new()
        } else {
            format!(" ;{}", rename_registers(&rename_args(raw_comment, rename_map)))
        };

        // ── Constructor call: `let x: A = A.new()` ──
        if raw_value.ends_with(".new()")
            && self.emit_constructor_call(line, &name, raw_value.trim_end_matches(".new()"))
        {
            return true;
        }

        // ── Method call as value: `let val: u64 = x.get_v()` ──
        if self.emit_method_call_value(line, &name, &raw_value) {
            return true;
        }

        // ── Struct instantiation: `let s: StructName` ──
        // Always in data segment (structs live in memory).
        if self.struct_defs.iter().any(|s| s.name == var_type) {
            self.data_lines.push(format!("{} {}{}", name, var_type, comment_suffix));
            // Track variable type for method dispatch.
            self.var_types.insert(name, var_type);
            return true;
        }

        // ── Array type: `let buf: [u8; 1024]` or `let buf: [u8; 1024] = [0; 1024]` ──
        // Always in data segment (arrays live in memory).
        if let Some(arr) = parse_array_type(&var_type) {
            let data_decl = emit_array_data(&name, &arr, &raw_value);
            self.data_lines.push(format!("{}{}", data_decl, comment_suffix));
            if self.in_function {
                self.bind_pointer_local(line, &name, &comment_suffix);
            }
            return true;
        }

        // `let name: type` without value and not a struct — skip.
        if raw_value.is_empty() {
            return true;
        }

        // ── `.len()` method: `msg.len()` → `$ - msg` or inline strlen ──
        if let Some(source) = parse_len_method(&raw_value) {
            self.let_length(&name, source, &comment_suffix, rename_map);
            return true;
        }

        let value = double_to_single_quotes(&self.resolve_names(&raw_value, rename_map));
        if !self.in_function {
            self.let_global_value(&name, &var_type, &value, &comment_suffix);
        } else if var_type == "str" {
            // String in function scope: global buffer plus a pointer to it.
            let data_decl = format!("{} {} {}", name, var_type, value);
            self.data_lines.push(transform_data_types(&data_decl));
            self.bind_pointer_local(line, &name, &comment_suffix);
        } else {
            self.let_register_value(line, &name, &value, &comment_suffix);
        }
        true
    }

    /// Start a struct literal: `let name: Type {`. Its fields follow on the next lines.
    fn open_struct_literal(&mut self, raw_trimmed: &str) -> bool {
        let Some(declaration) = raw_trimmed.strip_suffix('{') else {
            return false;
        };
        let Some((name, var_type, _)) = parse_let_decl(declaration.trim_end()) else {
            return false;
        };
        if !self.struct_defs.iter().any(|s| s.name == var_type) {
            return false;
        }

        // Track variable type for method dispatch.
        self.var_types.insert(name.clone(), var_type.clone());
        // Add struct instance to data segment.
        self.data_lines.push(format!("{} {}", name, var_type));
        self.in_struct_init = true;
        self.struct_init_name = name;
        self.struct_init_type = var_type;
        self.struct_init_fields.clear();
        true
    }

    /// Declarations without a type whose value is a constructor or method call:
    /// `let p = Point.new()` and `let v = p.get()`.
    fn let_untyped_call(&mut self, line: &str, raw_trimmed: &str, rename_map: &RenameMap) -> bool {
        let Some(eq_pos) = raw_trimmed.find('=') else {
            return false;
        };
        // A missing name (`let = ...`) leaves nothing between `let ` and `=`.
        let var_name = raw_trimmed[4..eq_pos].trim();
        let rhs = raw_trimmed[eq_pos + 1..].trim();
        if var_name.is_empty() || !var_name.chars().all(is_ident) {
            return false;
        }

        if rhs.ends_with(".new()") && self.emit_constructor_call(line, var_name, rhs.trim_end_matches(".new()")) {
            return true;
        }
        // References to args/locals in the call get renamed.
        !raw_trimmed.contains(':') && self.emit_method_call_value(line, var_name, &rename_args(rhs, rename_map))
    }

    /// Emit `name` as an instance of `struct_name`, initialized from its `new()`.
    /// Returns false if the struct has no constructor.
    fn emit_constructor_call(&mut self, line: &str, name: &str, struct_name: &str) -> bool {
        let Some(ctor_fields) = self.constructor_map.get(struct_name).cloned() else {
            return false;
        };
        // Track variable type for method dispatch.
        self.var_types.insert(name.to_string(), struct_name.to_string());

        // Emit initialized struct fields in data segment.
        if self.struct_defs.iter().any(|s| s.name == struct_name) {
            for (field_name, field_value) in &ctor_fields {
                let directive = self.field_directive(struct_name, field_name);
                let value = field_value.trim();
                let operand = if value.starts_with("&\"") || value.starts_with("&'") {
                    // Anonymous string: emit it separately and store its address.
                    let label = format!("__anon_str_{}", self.anon_str_counter);
                    self.anon_str_counter += 1;
                    let str_data = format!("{} db {}", label, double_to_single_quotes(&value[1..]));
                    self.data_lines.push(transform_data_types(&str_data));
                    label
                } else {
                    // The value may be an array init like [0; 1024].
                    convert_array_init_value(value, directive)
                };
                self.data_lines.push(format!("{}.{} {} {}", name, field_name, directive, operand));
            }
        }

        // If inside a function, also set up a register pointer.
        if self.in_function {
            self.bind_pointer_local(line, name, "");
        }
        true
    }

    /// Emit a method call and keep its result (`rax`) in a register named `var_name`.
    /// Returns false if `rhs` is not a call of a known method inside a function.
    fn emit_method_call_value(&mut self, line: &str, var_name: &str, rhs: &str) -> bool {
        if !self.in_function {
            return false;
        }
        let Some((obj_name, meth_name, args_str)) = parse_method_call_expr(rhs) else {
            return false;
        };
        let Some(struct_type) = self.var_types.get(obj_name) else {
            return false;
        };
        let Some(mangled) = self.method_map.get(&(struct_type.clone(), meth_name.to_string())) else {
            return false;
        };

        // Build the method call with &obj as first arg.
        let indent = indent_of(line);
        let call_line = if args_str.is_empty() {
            format!("{}{}(&{})", indent, mangled, obj_name)
        } else {
            format!("{}{}(&{}, {})", indent, mangled, obj_name, args_str)
        };
        for sub in transform_call(&call_line).split('\n') {
            if !sub.trim().is_empty() {
                self.code_lines.push(rename_registers(&transform_assignment(sub)));
            }
        }

        // Allocate a register for the return value (rax).
        if let Some(reg) = self.allocate_local(var_name) {
            self.code_lines.push(format!("{}mov {}, rax", indent, rename_registers(reg)));
        }
        true
    }

    /// Bind `name` to a register that holds the address of the data label `name`.
    fn bind_pointer_local(&mut self, line: &str, name: &str, comment_suffix: &str) {
        if let Some(reg) = self.allocate_local(name) {
            // `reg = &name` → `mov reg_hw, name`
            let assignment = format!("{}{} = &{}", indent_of(line), reg, name);
            self.push_assignment(&assignment, comment_suffix);
        }
    }

    /// Translate `reg = value` and add it to the code unless it has no effect.
    fn push_assignment(&mut self, assignment: &str, comment_suffix: &str) {
        let code = rename_registers(&transform_assignment(assignment));
        if !code.trim().is_empty() {
            self.code_lines.push(format!("{}{}", code, comment_suffix));
        }
    }

    /// `let name = source.len()`: an inline strlen loop for function arguments,
    /// a compile-time constant for data labels.
    fn let_length(&mut self, name: &str, source: &str, comment_suffix: &str, rename_map: &RenameMap) {
        // Check if `source` is a function parameter (rename it first).
        let source_reg = rename_map
            .iter()
            .find(|(pname, _)| pname == source)
            .map_or(source, |(_, preg)| preg.as_str());

        if self.in_function && ARGUMENT_REGISTERS.contains(&source_reg) {
            self.emit_inline_strlen(name, source_reg);
            return;
        }

        // Not a function param — it's a data-segment label.
        // Emit compile-time constant: `name = $ - source`.
        // Add null terminator after length calc so inline strlen works.
        self.data_lines.push(format!("{} = $ - {}{}", name, source, comment_suffix));
        self.data_lines.push("db 0".to_string()); // null terminator
    }

    /// Count bytes until the null terminator of the string at `source_reg`.
    fn emit_inline_strlen(&mut self, name: &str, source_reg: &str) {
        let label_id = self.code_lines.len(); // unique suffix
        let start_label = format!(".strlen_start_{}", label_id);
        let done_label = format!(".strlen_done_{}", label_id);

        // Allocate a local register for `name` (the result).
        let result_reg = match self.allocate_local(name) {
            Some(reg) => rename_registers(reg),
            None => {
                // Fallback: use rcx (not ideal but works for simple cases).
                self.current_local_map.push((name.to_string(), "rcx".to_string()));
                "rcx".to_string()
            }
        };

        self.code_lines.extend([
            format!("    xor {}, {}", result_reg, result_reg),
            format!("{}:", start_label),
            format!("    cmp byte [{} + {}], 0", source_reg, result_reg),
            format!("    je {}", done_label),
            format!("    inc {}", result_reg),
            format!("    jmp {}", start_label),
            format!("{}:", done_label),
        ]);
    }

    /// Integer or pointer inside a function: allocate a register and compute the value.
    fn let_register_value(&mut self, line: &str, name: &str, value: &str, comment_suffix: &str) {
        let indent = indent_of(line);
        let Some(reg) = self.allocate_local(name) else {
            // Out of registers — stack allocation placeholder.
            self.code_lines.push(format!(
                "{}; TODO: stack allocation for '{}'{}", indent, name, comment_suffix
            ));
            return;
        };

        // Try inline expression first: `let x = a + b`
        if let Some(expr_code) = transform_inline_expr(indent, &rename_registers(reg), value) {
            for sub in expr_code.split('\n') {
                if !sub.trim().is_empty() && !is_noop_mov(sub) {
                    self.code_lines.push(rename_registers(sub));
                }
            }
        } else {
            self.push_assignment(&format!("{}{} = {}", indent, reg, value), comment_suffix);
        }
    }

    /// Global scope: `let name: type = value` → `name type value` → data directive.
    fn let_global_value(&mut self, name: &str, var_type: &str, value: &str, comment_suffix: &str) {
        let data_decl = format!("{} {} {}", name, var_type, value);
        self.data_lines.push(format!("{}{}", transform_data_types(&data_decl), comment_suffix));
        // Auto-generate length constant for string literals.
        // Also add null terminator AFTER length calc so inline strlen works.
        if var_type == "str" {
            self.data_lines.push(format!("__{}_len = $ - {}", name, name));
            self.data_lines.push("db 0".to_string()); // null terminator
        }
    }
}
