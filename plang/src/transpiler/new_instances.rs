//! Struct instances created with a constructor: `let name: Name = Name.new(args)`.
//!
//! The instance is uninitialized memory at the end of the data segment. `new` is
//! compiled to an ordinary function `Name_new` that receives the address of the
//! instance. For an instance declared outside functions, `_start` calls it before the
//! first statement of `main`, in the order of the declarations. Inside a function it is
//! called at the place of the declaration.

use super::struct_blocks::is_string_reference;
use super::{RenameMap, Transpiler};
use crate::lowering::assignment::reorder_assignments;
use crate::lowering::declarations::parse_len_method;
use crate::lowering::expressions::{is_noop_mov, transform_inline_expr};
use crate::registers::{rename_args, rename_registers, CALLEE_SAVED_REGS, FN_ARG_REGS};
use crate::text::{is_ident, split_outside_quotes};
use crate::types::{array_element_info, struct_field_directive_with_defines};

/// Suffix of the function generated from `new`.
const CONSTRUCTOR_SUFFIX: &str = "_new";

/// Register for intermediate values of a constructor literal. It has no plang name,
/// so `ret0`, `ret1` and locals can be used as field values.
const SCRATCH: &str = "rcx";

/// The function generated from the `new` of a struct.
#[derive(Clone, Debug)]
pub struct Constructor {
    pub struct_name: String,
    pub code: Vec<String>,
}

/// Name of the function generated from `new`.
pub fn constructor_function(struct_name: &str) -> String {
    format!("{}{}", struct_name, CONSTRUCTOR_SUFFIX)
}

/// A line that stops the assembler with a message.
pub fn error_line(message: &str) -> String {
    format!("    err '{}'", message.replace('\'', "`"))
}

impl Transpiler<'_> {
    /// Handle `let name: Name = Name.new(args)` and `let name = Name.new(args)`.
    /// Outside functions the constructor is called from `_start`, inside a function at
    /// the place of the declaration. Returns false for any other line.
    pub(super) fn let_new_instance(&mut self, raw_trimmed: &str, rename_map: &RenameMap) -> bool {
        let Some((name, var_type, struct_name, args)) = parse_new_instance(raw_trimmed) else {
            return false;
        };

        self.shared.var_types.insert(name.to_string(), struct_name.to_string());
        self.instance_lines.push(format!("{} {}", name, struct_name));

        let mut code = Vec::new();
        if var_type.is_some_and(|ty| ty != struct_name) {
            code.push(error_line(&format!("{}: the declared type is not {}", name, struct_name)));
        }
        let args: Vec<&str> = split_outside_quotes(args, ',')
            .into_iter()
            .map(str::trim)
            .filter(|arg| !arg.is_empty())
            .collect();
        // The first register holds the address of the instance.
        if args.len() >= FN_ARG_REGS.len() {
            code.push(error_line(&format!("{}: new takes at most {} arguments", name, FN_ARG_REGS.len() - 1)));
        }
        let mut assignments = vec![(FN_ARG_REGS[0].to_string(), name.to_string())];
        for (register, arg) in FN_ARG_REGS[1..].iter().zip(args) {
            if self.is_argument_length(arg) {
                code.push(error_line(&format!("{}: assign {} to a local first", name, arg)));
            }
            assignments.push((register.to_string(), self.new_argument(arg, rename_map)));
        }
        reorder_assignments(&mut assignments);

        code.extend(
            assignments
                .iter()
                .map(|(register, value)| {
                    let value = if value.starts_with('\'') { value.clone() } else { rename_registers(value) };
                    format!("    mov {}, {}", rename_registers(register), value)
                })
                .filter(|line| !is_noop_mov(line)),
        );
        code.push(format!("    call {}", constructor_function(struct_name)));

        let target = if self.in_function { &mut self.code_lines } else { &mut self.static_inits };
        target.extend(code);
        true
    }

    /// Convert an argument of `new` to an operand with plang register names.
    fn new_argument(&mut self, arg: &str, rename_map: &RenameMap) -> String {
        if is_string_reference(arg) || parse_len_method(arg).is_some() {
            return self.struct_init_value(arg);
        }
        if arg.starts_with('\'') {
            return arg.to_string();
        }
        self.resolve_names(arg.strip_prefix('&').unwrap_or(arg), rename_map)
    }

    /// Returns true for `x.len()` where `x` is an argument or local. Its length is not
    /// a constant and has to be counted first.
    fn is_argument_length(&self, value: &str) -> bool {
        parse_len_method(value)
            .is_some_and(|source| self.rename_map().iter().any(|(known, _)| known == source))
    }

    /// Struct whose constructor is the current function.
    fn current_constructor(&self) -> Option<&str> {
        if !self.in_function {
            return None;
        }
        let struct_name = self.current_fn_name.strip_suffix(CONSTRUCTOR_SUFFIX)?;
        self.constructor_structs.contains(struct_name).then_some(struct_name)
    }

    /// Start the literal `Self {` of a constructor. Its fields follow on the next lines.
    pub(super) fn open_constructor_literal(&mut self, line: &str) -> bool {
        if line.trim() != "Self {" {
            return false;
        }
        let Some(struct_name) = self.current_constructor().map(str::to_string) else {
            return false;
        };
        self.in_struct_init = true;
        self.in_constructor_literal = true;
        self.struct_init_type = struct_name;
        self.struct_init_fields.clear();
        true
    }

    /// Store the values of a constructor literal in the instance.
    ///
    /// Arrays are filled last, because filling overwrites `rax`, `rcx` and `rdi`.
    pub(super) fn emit_constructor_literal(&mut self, fields: &[(String, String)]) {
        let (arrays, scalars): (Vec<_>, Vec<_>) =
            fields.iter().partition(|(name, _)| self.constructor_field(name).is_some_and(|(_, ty)| ty.starts_with('[')));
        for (name, value) in scalars.into_iter().chain(arrays) {
            let Some((address, ty)) = self.constructor_field(name) else {
                let message = format!("{} has no field {}", self.struct_init_type, name);
                self.code_lines.push(error_line(&message));
                continue;
            };
            if ty.starts_with('[') {
                self.emit_array_fill(name, &address, &ty, value);
            } else {
                self.emit_field_store(name, &address, &ty, value);
            }
        }
    }

    /// Address (`rbx + 8`) and type of a field of the instance under construction.
    fn constructor_field(&self, field_name: &str) -> Option<(String, String)> {
        let definition = self.shared.struct_defs.iter().find(|s| s.name == self.struct_init_type)?;
        let field = definition.fields.iter().find(|f| f.name == field_name)?;
        let offset = definition.field_offset_with_defines(field_name, &self.shared.defines)?;
        // The instance is the first argument.
        let instance = CALLEE_SAVED_REGS[0];
        let address = if offset == 0 { instance.to_string() } else { format!("{} + {}", instance, offset) };
        Some((address, field.ty.clone()))
    }

    /// `field: value` for an integer or a pointer, stored with the size of the field.
    fn emit_field_store(&mut self, name: &str, address: &str, ty: &str, value: &str) {
        let size = struct_field_directive_with_defines(ty, &self.shared.defines).map_or(8, |(_, size)| size);
        let (keyword, scratch_part) = match size {
            1 => ("byte", "cl"),
            2 => ("word", "cx"),
            4 => ("dword", "ecx"),
            _ => ("qword", SCRATCH),
        };

        if self.is_argument_length(value) {
            self.code_lines.push(error_line(&format!("{}: assign {} to a local first", name, value)));
            return;
        }

        let operand = self.constructor_value(value);
        let is_small_number = operand.parse::<i32>().is_ok();
        let is_register = size == 8 && CONSTRUCTOR_VALUE_REGISTERS.contains(&operand.as_str());
        if is_small_number || is_register {
            self.code_lines.push(format!("    mov {} [{}], {}", keyword, address, operand));
            return;
        }
        self.emit_load(SCRATCH, &operand);
        self.code_lines.push(format!("    mov {} [{}], {}", keyword, address, scratch_part));
    }

    /// `field: [value; count]`. The number of elements comes from the type of the field.
    fn emit_array_fill(&mut self, name: &str, address: &str, ty: &str, value: &str) {
        let fill_value = array_parts(value).map(|(fill, _)| self.constructor_value(fill));
        let (Some(fill_value), Some((directive, _)), Some((_, count))) =
            (fill_value, array_element_info(ty), array_parts(ty))
        else {
            let message = format!("{}: an array field needs a value of the form [value; count]", name);
            self.code_lines.push(error_line(&message));
            return;
        };
        self.emit_load("rax", &fill_value);
        self.code_lines.extend([
            format!("    lea rdi, [{}]", address),
            format!("    mov rcx, {}", count),
            // `db` → `stosb`, `dq` → `stosq`
            format!("    rep stos{}", &directive[1..]),
        ]);
    }

    /// Convert a value of a constructor literal to an operand or a simple expression.
    fn constructor_value(&mut self, raw_value: &str) -> String {
        let value = raw_value.trim();
        if is_string_reference(value) || parse_len_method(value).is_some() {
            return self.struct_init_value(value);
        }
        if value.starts_with('\'') {
            return value.to_string();
        }
        let value = value.strip_prefix('&').unwrap_or(value);
        let rename_map = self.rename_map();
        let renamed = rename_args(value, &rename_map);
        rename_registers(&self.resolve_names(&renamed, &Vec::new()))
    }

    /// Load an operand or the result of `a OP b` into a register.
    fn emit_load(&mut self, register: &str, value: &str) {
        let code = transform_inline_expr("    ", register, value)
            .filter(|_| !value.starts_with('\''))
            .unwrap_or_else(|| format!("    mov {}, {}", register, value));
        self.code_lines.extend(code.split('\n').filter(|l| !is_noop_mov(l)).map(str::to_string));
    }

    /// Move a finished constructor out of the ordinary code. Only constructors that
    /// are used become part of the output.
    pub(super) fn collect_constructor(&mut self, struct_name: String) {
        let code = self.code_lines.split_off(self.fn_code_start_idx);
        self.constructors.push(Constructor { struct_name, code });
    }

    /// Name of the struct if the function being closed is its constructor.
    pub(super) fn closing_constructor(&self) -> Option<String> {
        self.current_constructor().map(str::to_string)
    }
}

/// Registers that can be stored directly in an 8-byte field.
const CONSTRUCTOR_VALUE_REGISTERS: &[&str] = &[
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp",
    "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];

/// Split `[a; b]` into `a` and `b`: a type into element type and length, an array
/// value into fill value and length.
fn array_parts(text: &str) -> Option<(&str, &str)> {
    let inner = text.trim().strip_prefix('[')?.strip_suffix(']')?;
    let (first, second) = inner.rsplit_once(';')?;
    Some((first.trim(), second.trim()))
}

/// Split `let name: Type = Name.new(args)` into name, declared type, `Name` and `args`.
fn parse_new_instance(line: &str) -> Option<(&str, Option<&str>, &str, &str)> {
    let is_name = |text: &str| !text.is_empty() && text.chars().all(is_ident);

    let (target, call) = line.strip_prefix("let ")?.split_once('=')?;
    let (name, var_type) = match target.split_once(':') {
        Some((name, ty)) => (name.trim(), Some(ty.trim())),
        None => (target.trim(), None),
    };
    let (struct_name, rest) = call.trim().split_once('.')?;
    let args = rest.strip_prefix("new")?.trim_start().strip_prefix('(')?.strip_suffix(')')?;
    (is_name(name) && is_name(struct_name)).then_some((name, var_type, struct_name, args))
}
