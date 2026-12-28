//! The main pass over a `.p` file.
//!
//! `Transpiler` holds all state that lives between lines: collected data and code,
//! the current function, its named registers and open control flow blocks. Each line
//! is offered to the handlers in a fixed order until one of them accepts it.
//! The handlers are grouped by topic in the submodules.

/// Loops, conditions, `match` and closing braces.
mod control_flow;
/// The method `destroy`: removal of instances and checks after it.
mod destructors;
/// Function prologue and epilogue.
mod functions;
/// `use` of other files.
mod includes;
/// Code and data for `let` declarations.
mod let_declarations;
/// Assembly of the final `.asm` text.
pub mod output;
/// Statements inside functions and ordinary lines.
mod statements;
/// Struct instances created with `Name.new(args)`, and constructors.
mod new_instances;
/// Length constants of string data.
mod string_lengths;
/// Multi-line `struct` definitions and struct literals.
mod struct_blocks;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::lowering::fat_pointers::prescan_fn_signatures;
use crate::registers::{rename_args, LOCAL_VAR_REGS};
use crate::structs::definitions::{parse_struct_open, StructDef, StructField};
use crate::structs::fields::replace_struct_fields;
use crate::structs::impls::{
    build_method_map, inject_methods_as_functions, parse_impl_blocks,
};
use crate::structs::prescan::{prescan_struct_defs_with_defines, prescan_use_files_for_structs};
use crate::text::split_comment;
use crate::types::{collect_defines, struct_field_directive_with_defines};
use control_flow::ControlBlock;
use output::TranspileResult;
use destructors::DestroyedObject;
use new_instances::Constructor;

/// Names of arguments and locals paired with the registers that hold them.
type RenameMap = Vec<(String, String)>;

/// What the files of one program know about each other. A file merged with `use` starts
/// with everything known so far, and what it adds stays known afterwards.
#[derive(Default)]
pub struct Shared {
    /// `.p` files that are already part of the output.
    pub already_included: HashSet<PathBuf>,
    pub defines: HashMap<String, String>,
    pub struct_defs: Vec<StructDef>,
    /// (struct, method) → name of the generated function.
    pub method_map: HashMap<(String, String), String>,
    /// Struct instances and their types, for method calls.
    pub var_types: HashMap<String, String>,
    /// Counter for the names of generated strings.
    pub anon_str_counter: usize,
}

/// State of the main pass over one source file.
#[derive(Default)]
pub struct Transpiler<'a> {
    /// Directory of the source file, used to resolve `use` paths.
    source_dir: Option<&'a Path>,
    /// State shared with the other files of the program.
    shared: Shared,

    /// Structs of this file that have a `new`.
    constructor_structs: HashSet<String>,

    // Collected output.
    includes: Vec<String>,
    data_lines: Vec<String>,
    instance_lines: Vec<String>, // uninitialized, placed at the end of the data segment
    static_inits: Vec<String>, // constructor calls for the beginning of `_start`
    constructors: Vec<Constructor>,
    code_lines: Vec<String>,

    // Current function.
    in_function: bool,
    current_fn_name: String,
    current_fn_saved_regs: usize, // how many callee-saved regs were pushed
    fn_code_start_idx: usize,     // index in code_lines where current fn starts
    current_arg_map: RenameMap,
    current_local_map: RenameMap,
    local_var_count: usize,
    current_struct_params: Vec<(String, String)>, // (register, struct_type)
    current_struct_locals: Vec<(String, String)>, // the same for `let p: Name = pointer`
    destroyed_objects: Vec<DestroyedObject>,

    // Struct definition being parsed.
    in_struct: bool,
    current_struct_name: String,
    current_struct_fields: Vec<StructField>,

    // Struct literal being parsed.
    in_struct_init: bool,
    in_constructor_literal: bool, // the literal is the `Self { ... }` of a `new`
    struct_init_name: String,
    struct_init_type: String,
    struct_init_fields: Vec<(String, String)>, // (field_name, raw_value)

    // Counters for generated names.
    label_counter: usize,

    // Control flow.
    control_stack: Vec<ControlBlock>,
    in_match_body: bool,
    match_arm_open: bool, // true when inside a match arm's `{ ... }`
}

impl Transpiler<'_> {
    /// Transpile one source file, including the `.p` files it uses.
    pub fn transpile(
        content: &str,
        source_dir: Option<&Path>,
        shared: &mut Shared,
    ) -> TranspileResult {
        // ── Collect `define` constants before anything else ───────
        let mut defines = shared.defines.clone();
        defines.extend(collect_defines(content));

        // ── Pre-scan struct definitions from `use`-d .p files ────
        // We need struct definitions from included files BEFORE inject_methods_as_functions,
        // so that `field` can be resolved even when the struct is in another file.
        let mut prescanned_structs = prescan_struct_defs_with_defines(content, &defines);
        prescan_use_files_for_structs(content, source_dir, &mut prescanned_structs, &mut defines);
        // Structs of files that were merged earlier.
        for known in &shared.struct_defs {
            if !prescanned_structs.iter().any(|s| s.name == known.name) {
                prescanned_structs.push(known.clone());
            }
        }

        // ── Pre-process impl blocks ──────────────────────────────
        let (impl_blocks, content_without_impls) = parse_impl_blocks(content);
        shared.defines = defines;
        shared.method_map.extend(build_method_map(&impl_blocks));
        let constructor_structs = impl_blocks
            .iter()
            .filter(|block| block.methods.iter().any(|m| m.is_constructor))
            .map(|block| block.struct_name.clone())
            .collect();
        // Inject methods as regular functions at the end of source.
        // Now prescanned_structs includes structs from `use`-d files,
        // so self.field → field replacement works for cross-file structs.
        let injected_methods = inject_methods_as_functions(&impl_blocks, &prescanned_structs);
        let full_content = format!("{}{}", content_without_impls, injected_methods);

        // Pre-scan function signatures for fat-pointer &str support.
        let _fn_signatures = prescan_fn_signatures(&full_content);

        let mut transpiler = Transpiler {
            source_dir,
            shared: std::mem::take(shared),
            constructor_structs,
            ..Default::default()
        };
        for line in full_content.lines() {
            transpiler.process_source_line(line);
        }
        transpiler.append_missing_string_lengths();

        *shared = transpiler.shared;
        TranspileResult {
            includes: transpiler.includes,
            data_lines: transpiler.data_lines,
            instance_lines: transpiler.instance_lines,
            static_inits: transpiler.static_inits,
            constructors: transpiler.constructors,
            code_lines: transpiler.code_lines,
        }
    }

    /// Offer one source line to the handlers. The order matters.
    fn process_source_line(&mut self, line: &str) {
        // Lines that belong to an open multi-line struct block.
        if self.handle_struct_definition(line) || self.handle_struct_init(line) {
            return;
        }
        if let Some(sname) = parse_struct_open(line) {
            self.in_struct = true;
            self.current_struct_name = sname;
            self.current_struct_fields.clear();
            return;
        }

        if self.open_constructor_literal(line) {
            return;
        }

        if self.in_function {
            self.track_destroyed_objects(line);
        }

        let rename_map = self.rename_map();

        let (raw_code_orig, raw_comment) = split_comment(line);
        // Strip trailing semicolons early so parse_let_decl and parse_len_method work.
        let raw_code = strip_semicolons(raw_code_orig);

        // `let` is checked BEFORE rename_args: the name is a declaration (must not be
        // renamed), and `.len()` refers to the original data label, not a register.
        if self.handle_let(line, raw_code, raw_comment, &rename_map) {
            return;
        }

        // Control flow must be handled BEFORE classify_line because `}` has
        // different meanings depending on context.
        let resolved = self.resolve_names(raw_code, &rename_map);
        let code = resolved.trim();
        let indent = indent_of(line);
        if self.handle_control_flow(code, indent) {
            return;
        }
        if self.in_function && self.handle_statement(line, code, indent, &rename_map) {
            return;
        }

        self.handle_ordinary_line(line, &rename_map);
    }

    /// Generate a unique local label such as `.__loop_1`.
    fn next_label(&mut self, prefix: &str) -> String {
        self.label_counter += 1;
        format!(".__{}_{}", prefix, self.label_counter)
    }

    /// Names visible at this point (locals shadow args). Empty outside functions.
    fn rename_map(&self) -> RenameMap {
        if !self.in_function {
            return Vec::new();
        }
        self.current_local_map
            .iter()
            .chain(self.current_arg_map.iter())
            .cloned()
            .collect()
    }

    /// Replace argument and local names with registers, then struct field names
    /// with memory operands.
    fn resolve_names(&self, text: &str, rename_map: &RenameMap) -> String {
        let renamed = rename_args(text, rename_map);
        replace_struct_fields(
            &renamed,
            &self.current_struct_params,
            &self.current_struct_locals,
            &self.shared.struct_defs, &self.shared.defines)
    }

    /// Struct type of `object` in a method call. `object` is an instance, or a
    /// pointer in a local or argument, given by its name or register. Pointers hide instances.
    fn object_type(&self, object: &str) -> Option<String> {
        let pointer_type = self.current_local_map
            .iter()
            .chain(&self.current_arg_map)
            .find(|(name, register)| name == object || register == object)
            .and_then(|(_, register)| {
                self.current_struct_locals.iter().chain(&self.current_struct_params).find(|(r, _)| r == register)
            })
            .map(|(_, struct_name)| struct_name);
        pointer_type.or_else(|| self.shared.var_types.get(object)).cloned()
    }

    /// Reserve the next free local register for `name`.
    /// Returns `None` when all of them are taken.
    fn allocate_local(&mut self, name: &str) -> Option<&'static str> {
        let reg = *LOCAL_VAR_REGS.get(self.local_var_count)?;
        self.local_var_count += 1;
        self.current_local_map.push((name.to_string(), reg.to_string()));
        Some(reg)
    }

    /// Data directive for a struct field, `dq` if the struct or field is unknown.
    fn field_directive(&self, struct_name: &str, field_name: &str) -> &'static str {
        self.shared.struct_defs
            .iter()
            .find(|s| s.name == struct_name)
            .and_then(|s| s.fields.iter().find(|f| f.name == field_name))
            .and_then(|f| struct_field_directive_with_defines(&f.ty, &self.shared.defines))
            .map(|(directive, _)| directive)
            .unwrap_or("dq")
    }
}

/// Leading whitespace of a line.
fn indent_of(line: &str) -> &str {
    &line[..line.len() - line.trim_start().len()]
}

/// Remove trailing semicolons. Without them the line is returned unchanged.
fn strip_semicolons(line: &str) -> &str {
    let trimmed = line.trim_end();
    if trimmed.ends_with(';') {
        trimmed.trim_end_matches(';')
    } else {
        line
    }
}
