use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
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
    struct_field_directive_with_defines(ty, &HashMap::new())
}

fn struct_field_directive_with_defines(ty: &str, defines: &HashMap<String, String>) -> Option<(&'static str, usize)> {
    match ty {
        "i8"  | "u8"  => Some(("db", 1)),
        "i16" | "u16" => Some(("dw", 2)),
        "i32" | "u32" => Some(("dd", 4)),
        "i64" | "u64" => Some(("dq", 8)),
        "&str"         => Some(("dq", 8)), // pointer
        _ => {
            // Check for array type: [u8; 1024]
            if let Some(arr) = parse_array_type_with_defines(ty, defines) {
                Some((arr.directive, arr.element_size * arr.count))
            } else {
                None
            }
        }
    }
}

/// Get element size for a struct field type, with fallback to base-type parsing for arrays
/// when defines can't resolve the count.
fn resolve_elem_size(ty: &str, defines: &HashMap<String, String>) -> usize {
    match struct_field_directive_with_defines(ty, defines) {
        Some(("db", _)) => 1,
        Some(("dw", _)) => 2,
        Some(("dd", _)) => 4,
        Some(("dq", _)) => 8,
        _ => array_element_info(ty).map(|(_, s)| s).unwrap_or(8),
    }
}

/// Extract element size from an array type like `[u8; WHATEVER]` without resolving count.
/// Returns the directive and element size based on the base type alone.
fn array_element_info(ty: &str) -> Option<(&'static str, usize)> {
    let trimmed = ty.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let semi_pos = inner.find(';')?;
    let elem_type = inner[..semi_pos].trim();
    match elem_type {
        "i8"  | "u8"  => Some(("db", 1)),
        "i16" | "u16" => Some(("dw", 2)),
        "i32" | "u32" => Some(("dd", 4)),
        "i64" | "u64" => Some(("dq", 8)),
        _ => None,
    }
}

/// Parsed array type: `[u8; 1024]` → element_type="u8", count=1024
#[derive(Clone, Debug)]
struct ArrayType {
    element_type: String,
    directive: &'static str,
    element_size: usize,
    count: usize,
}

/// Collect `define NAME VALUE` constants from source for use in struct parsing.
fn collect_defines(source: &str) -> HashMap<String, String> {
    let mut defines = HashMap::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("define ") {
            let parts: Vec<&str> = rest.splitn(2, char::is_whitespace).collect();
            if parts.len() == 2 {
                defines.insert(parts[0].trim().to_string(), parts[1].trim().to_string());
            }
        }
    }
    defines
}

/// Parse array type syntax: `[u8; 1024]` → ArrayType
/// Also resolves define constants in the count position (e.g., `[u8; MEMBOX_SIZE]`).
fn parse_array_type(ty: &str) -> Option<ArrayType> {
    parse_array_type_with_defines(ty, &HashMap::new())
}

fn parse_array_type_with_defines(ty: &str, defines: &HashMap<String, String>) -> Option<ArrayType> {
    let trimmed = ty.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1]; // "u8; 1024"
    let semi_pos = inner.find(';')?;
    let elem_type = inner[..semi_pos].trim();
    let count_str = inner[semi_pos + 1..].trim();
    // Try parsing as number first, then resolve defines.
    let count: usize = if let Ok(n) = count_str.parse() {
        n
    } else if let Some(val) = defines.get(count_str) {
        val.parse().ok()?
    } else {
        return None;
    };
    if count == 0 { return None; }

    let (directive, element_size) = match elem_type {
        "i8"  | "u8"  => ("db", 1),
        "i16" | "u16" => ("dw", 2),
        "i32" | "u32" => ("dd", 4),
        "i64" | "u64" => ("dq", 8),
        _ => return None,
    };

    Some(ArrayType {
        element_type: elem_type.to_string(),
        directive,
        element_size,
        count,
    })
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
        self.to_fasm_with_defines(&HashMap::new())
    }

    fn to_fasm_with_defines(&self, defines: &HashMap<String, String>) -> String {
        let mut out = format!("struc {}\n", self.name);
        out.push_str("    label .\n");
        for f in &self.fields {
            if let Some(arr) = parse_array_type_with_defines(&f.ty, defines) {
                // Array field: `.buf db 1024 dup ?`
                out.push_str(&format!("    .{} {} {} dup ?\n", f.name, arr.directive, arr.count));
            } else if let Some((directive, _)) = struct_field_directive_with_defines(&f.ty, defines) {
                out.push_str(&format!("    .{} {} ?\n", f.name, directive));
            }
        }
        out.push_str("end struc\n");
        out
    }

    /// Compute byte offset of a field within the struct.
    fn field_offset(&self, field_name: &str) -> Option<usize> {
        self.field_offset_with_defines(field_name, &HashMap::new())
    }

    fn field_offset_with_defines(&self, field_name: &str, defines: &HashMap<String, String>) -> Option<usize> {
        let mut offset = 0;
        for f in &self.fields {
            if f.name == field_name {
                return Some(offset);
            }
            if let Some((_, size)) = struct_field_directive_with_defines(&f.ty, defines) {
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
    parse_struct_field_with_defines(line, &HashMap::new())
}

fn parse_struct_field_with_defines(line: &str, defines: &HashMap<String, String>) -> Option<StructField> {
    let trimmed = line.trim();
    let colon_pos = trimmed.find(':')?;
    let name = trimmed[..colon_pos].trim().to_string();
    if name.is_empty() { return None; }
    let ty = trimmed[colon_pos + 1..].trim().trim_end_matches(',').trim().to_string();
    if ty.is_empty() { return None; }
    // Basic type validation: must look like a known primitive, &str, or array [T; N].
    // We do NOT reject the field when a define constant can't be resolved yet —
    // the field must stay in the struct so inject_methods can replace `self.field`.
    // Offset/size computation handles unresolved types gracefully (defaults to 8).
    let is_known_base = matches!(ty.as_str(),
        "i8" | "u8" | "i16" | "u16" | "i32" | "u32" | "i64" | "u64" | "&str"
    );
    let is_array = ty.starts_with('[') && ty.ends_with(']') && ty.contains(';');
    if !is_known_base && !is_array {
        // Try to resolve with defines — if still unknown, skip.
        if struct_field_directive_with_defines(&ty, defines).is_none() {
            return None;
        }
    }
    Some(StructField { name, ty })
}

/// A method defined inside an `impl` block.
#[derive(Clone, Debug)]
struct MethodDef {
    name: String,
    args: Vec<(String, String)>,  // explicit args (not including self)
    body: Vec<String>,
    is_constructor: bool,
    /// For `new()` constructor: the struct literal fields parsed from body.
    constructor_fields: Vec<(String, String)>, // (field_name, value)
}

/// An `impl` block with methods for a struct.
#[derive(Clone, Debug)]
struct ImplBlock {
    struct_name: String,
    methods: Vec<MethodDef>,
}

/// Parse all `impl StructName { ... }` blocks from source.
/// Returns the blocks found and the source with impl blocks removed.
fn parse_impl_blocks(source: &str) -> (Vec<ImplBlock>, String) {
    let mut blocks: Vec<ImplBlock> = Vec::new();
    let mut cleaned = String::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let trimmed = lines[i].trim();

        // Detect `impl StructName {`
        if let Some(rest) = trimmed.strip_prefix("impl ") {
            let rest = rest.trim();
            if let Some(name) = rest.strip_suffix('{') {
                let struct_name = name.trim().to_string();
                if !struct_name.is_empty() && struct_name.chars().all(|c| is_ident(c)) {
                    i += 1;
                    let mut methods = Vec::new();

                    // Parse methods inside the impl block.
                    while i < lines.len() {
                        let mtrimmed = lines[i].trim();

                        // End of impl block.
                        if mtrimmed == "}" {
                            i += 1;
                            break;
                        }

                        // Skip empty lines.
                        if mtrimmed.is_empty() || mtrimmed.starts_with("//") {
                            i += 1;
                            continue;
                        }

                        // Parse method: `fn name(args) {`
                        if let Some(fn_rest) = mtrimmed.strip_prefix("fn ") {
                            let fn_rest = fn_rest.trim_start();
                            if let Some(paren_pos) = fn_rest.find('(') {
                                let method_name = fn_rest[..paren_pos].trim().to_string();
                                let after_name = fn_rest[paren_pos..].trim();

                                if after_name.starts_with('(')
                                    && after_name.ends_with('{')
                                    && after_name.contains(')')
                                {
                                    let paren_open = 0; // relative to after_name
                                    let paren_close = after_name.find(')').unwrap();
                                    let args_str = after_name[paren_open + 1..paren_close].trim();

                                    // Parse explicit arguments.
                                    let mut args = Vec::new();
                                    if !args_str.is_empty() {
                                        for arg in args_str.split(',') {
                                            let arg = arg.trim();
                                            if let Some(colon) = arg.find(':') {
                                                let aname = arg[..colon].trim().to_string();
                                                let atype = arg[colon + 1..].trim().to_string();
                                                args.push((aname, atype));
                                            } else if !arg.is_empty() {
                                                args.push((arg.to_string(), String::new()));
                                            }
                                        }
                                    }

                                    // Collect body lines until closing `}`.
                                    i += 1;
                                    let mut body = Vec::new();
                                    let mut brace_depth = 1;
                                    while i < lines.len() {
                                        let bline = lines[i];
                                        let bt = bline.trim();

                                        // Track braces for nested blocks.
                                        for ch in bt.chars() {
                                            if ch == '{' { brace_depth += 1; }
                                            if ch == '}' { brace_depth -= 1; }
                                        }

                                        if brace_depth == 0 {
                                            i += 1;
                                            break;
                                        }

                                        body.push(bline.to_string());
                                        i += 1;
                                    }

                                    let is_constructor = method_name == "new";
                                    let mut constructor_fields = Vec::new();

                                    if is_constructor {
                                        // Parse the struct literal from body.
                                        // Supports:
                                        //   Multi-line: `StructName {` then `field: value` lines, then `}`
                                        //   Single-line: `StructName { field: value, field2: value2 }`
                                        let mut parsing_literal = false;
                                        for bline in &body {
                                            let bt = bline.trim();
                                            if !parsing_literal {
                                                // Check single-line: `StructName { ... }` or `Self { ... }`
                                                if (bt.starts_with(&struct_name) || bt.starts_with("Self"))
                                                    && bt.contains('{')
                                                    && bt.ends_with('}')
                                                {
                                                    // Single-line struct literal: `Point { x: 10  y: 20 }`
                                                    let brace_start = bt.find('{').unwrap();
                                                    let inner = bt[brace_start + 1..bt.len() - 1].trim();
                                                    // Split by field: each `name: value` pair.
                                                    // Use regex-like scan: find `word:` patterns.
                                                    let mut fields_str = inner.to_string();
                                                    // Remove trailing/leading commas.
                                                    fields_str = fields_str.trim_matches(',').trim().to_string();
                                                    // Split on whitespace or comma, then re-join as `field: value` pairs.
                                                    // Approach: find all `ident: value` by scanning for `:`.
                                                    let parts: Vec<&str> = inner.split_whitespace().collect();
                                                    let mut pi = 0;
                                                    while pi < parts.len() {
                                                        let part = parts[pi].trim_end_matches(',');
                                                        if part.ends_with(':') {
                                                            // `field:` followed by value
                                                            let fname = part[..part.len()-1].to_string();
                                                            if pi + 1 < parts.len() {
                                                                let fval = parts[pi + 1].trim_end_matches(',').to_string();
                                                                if !fname.is_empty() && !fval.is_empty() {
                                                                    constructor_fields.push((fname, fval));
                                                                }
                                                                pi += 2;
                                                            } else {
                                                                pi += 1;
                                                            }
                                                        } else if let Some(colon) = part.find(':') {
                                                            // `field:value` without space
                                                            let fname = part[..colon].to_string();
                                                            let fval = part[colon + 1..].trim_end_matches(',').to_string();
                                                            if !fname.is_empty() && !fval.is_empty() {
                                                                constructor_fields.push((fname, fval));
                                                            }
                                                            pi += 1;
                                                        } else {
                                                            pi += 1;
                                                        }
                                                    }
                                                    break;
                                                }

                                                // Multi-line: `StructName {` or `Self {`
                                                if (bt.starts_with(&struct_name) || bt.starts_with("Self"))
                                                    && bt.ends_with('{')
                                                {
                                                    parsing_literal = true;
                                                    continue;
                                                }
                                                // Other line: skip
                                            } else {
                                                if bt == "}" { break; }
                                                // Parse `field: value` or `field: value,`
                                                if let Some(colon) = bt.find(':') {
                                                    let fname = bt[..colon].trim().to_string();
                                                    let fval = bt[colon + 1..]
                                                        .trim()
                                                        .trim_end_matches(',')
                                                        .trim()
                                                        .to_string();
                                                    if !fname.is_empty() && !fval.is_empty() {
                                                        constructor_fields.push((fname, fval));
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    methods.push(MethodDef {
                                        name: method_name,
                                        args,
                                        body,
                                        is_constructor,
                                        constructor_fields,
                                    });
                                    continue;
                                }
                            }
                        }

                        i += 1;
                    }

                    blocks.push(ImplBlock {
                        struct_name,
                        methods,
                    });
                    continue;
                }
            }
        }

        // Not inside an impl block — keep the line.
        cleaned.push_str(lines[i]);
        cleaned.push('\n');
        i += 1;
    }

    (blocks, cleaned)
}

/// Convert non-constructor methods from impl blocks into regular function source lines.
/// Methods get mangled name `StructName_method` and implicit `self: &StructName` first arg.
/// `self.field` references in body are converted to bare `field` references,
/// which the existing struct field replacement will then handle.
fn inject_methods_as_functions(impl_blocks: &[ImplBlock], struct_defs: &[StructDef]) -> String {
    let mut result = String::new();

    // Collect all method names per struct for intra-impl resolution.
    let mut struct_methods: HashMap<String, Vec<String>> = HashMap::new();
    for block in impl_blocks {
        let methods: Vec<String> = block.methods.iter()
            .filter(|m| !m.is_constructor)
            .map(|m| m.name.clone())
            .collect();
        struct_methods.entry(block.struct_name.clone())
            .or_default()
            .extend(methods);
    }

    for block in impl_blocks {
        // Look up the struct definition to know field names.
        let sdef = struct_defs.iter().find(|s| s.name == block.struct_name);
        // Debug: show which struct and fields are available for injection.
        if let Some(sd) = sdef {
            eprintln!("[inject] struct '{}' found with {} fields: {:?}",
                      block.struct_name,
                      sd.fields.len(),
                      sd.fields.iter().map(|f| format!("{}:{}", f.name, f.ty)).collect::<Vec<_>>()
            );
        } else {
            eprintln!("[inject] WARNING: struct '{}' NOT FOUND in struct_defs ({} defs available)",
                      block.struct_name,
                      struct_defs.len()
            );
        }
        // Get sibling method names for this struct.
        let sibling_methods = struct_methods.get(&block.struct_name);

        for method in &block.methods {
            if method.is_constructor {
                continue; // Constructors are handled separately at call site.
            }

            // Build argument list: self: &StructName, explicit_args...
            let mut all_args = vec![format!("self: &{}", block.struct_name)];
            for (aname, atype) in &method.args {
                if atype.is_empty() {
                    all_args.push(aname.clone());
                } else {
                    all_args.push(format!("{}: {}", aname, atype));
                }
            }

            let mangled_name = format!("{}_{}", block.struct_name, method.name);
            result.push_str(&format!(
                "fn {} ({}) {{\n",
                mangled_name,
                all_args.join(", ")
            ));

            // Collect parameter names (excluding `self`) for collision detection.
            let param_names: Vec<String> = method.args.iter()
                .map(|(n, _)| n.clone())
                .collect();

            for body_line in &method.body {
                // Replace `self.field` → bare `field` for each known field,
                // but if `field` name collides with a parameter, use `__self_field` prefix.
                let mut processed = body_line.clone();
                if let Some(sd) = sdef {
                    for field in &sd.fields {
                        let self_field = format!("self.{}", field.name);
                        if processed.contains(&self_field) {
                            if param_names.contains(&field.name) {
                                // Collision: use unique prefix.
                                let safe_name = format!("__self_{}", field.name);
                                processed = processed.replace(&self_field, &safe_name);
                            } else {
                                processed = processed.replace(&self_field, &field.name);
                            }
                        }
                    }
                }

                // Intra-impl method call: `method_name(args)` → `StructName_method(self, args)`
                // Check if any sibling method is called without `self.` prefix.
                if let Some(siblings) = sibling_methods {
                    let ptrimmed = processed.trim();
                    for sib_name in siblings {
                        let call_prefix = format!("{}(", sib_name);
                        if ptrimmed.starts_with(&call_prefix) {
                            let mangled_sib = format!("{}_{}", block.struct_name, sib_name);
                            // Extract args inside parens.
                            let rest = &ptrimmed[sib_name.len()..]; // "(args)"
                            if let Some(close) = rest.rfind(')') {
                                let args_inner = rest[1..close].trim();
                                let pindent = " ".repeat(processed.len() - processed.trim_start().len());
                                if args_inner.is_empty() {
                                    processed = format!("{}{}(self)", pindent, mangled_sib);
                                } else {
                                    processed = format!("{}{}(self, {})", pindent, mangled_sib, args_inner);
                                }
                            }
                            break;
                        }
                    }
                }

                // Normalize indentation: strip extra leading spaces from impl nesting,
                // keep 4-space indent for function body.
                let trimmed = processed.trim();
                if !trimmed.is_empty() {
                    result.push_str(&format!("    {}\n", trimmed));
                } else {
                    result.push('\n');
                }
            }

            result.push_str("}\n\n");
        }
    }

    result
}

/// Convert array init value like `[0; 1024]` to fasmg `1024 dup(0)`.
/// If the value isn't an array init, return it as-is.
fn convert_array_init_value(value: &str, _directive: &str) -> String {
    let v = value.trim();
    if v.starts_with('[') && v.ends_with(']') {
        let inner = v[1..v.len()-1].trim();
        if let Some(semi) = inner.find(';') {
            let fill = inner[..semi].trim();
            let count = inner[semi+1..].trim();
            return format!("{} dup({})", count, fill);
        }
    }
    value.to_string()
}

/// Build a map of StructName → constructor fields for `new()` methods.
fn build_constructor_map(impl_blocks: &[ImplBlock]) -> HashMap<String, Vec<(String, String)>> {
    let mut map = HashMap::new();
    for block in impl_blocks {
        for method in &block.methods {
            if method.is_constructor && !method.constructor_fields.is_empty() {
                map.insert(block.struct_name.clone(), method.constructor_fields.clone());
            }
        }
    }
    map
}

/// Quick pre-scan for struct definitions to get field info before the main pass.
fn prescan_struct_defs(source: &str) -> Vec<StructDef> {
    prescan_struct_defs_with_defines(source, &HashMap::new())
}

fn prescan_struct_defs_with_defines(source: &str, defines: &HashMap<String, String>) -> Vec<StructDef> {
    let mut defs = Vec::new();
    let mut in_struct = false;
    let mut name = String::new();
    let mut fields = Vec::new();

    for line in source.lines() {
        let trimmed = line.trim();
        if in_struct {
            if trimmed == "}" {
                defs.push(StructDef { name: name.clone(), fields: fields.clone() });
                in_struct = false;
                name.clear();
                fields.clear();
                continue;
            }
            if trimmed.is_empty() { continue; }
            let (field_code, _) = split_comment(trimmed);
            if let Some(field) = parse_struct_field_with_defines(field_code, defines) {
                fields.push(field);
            }
            continue;
        }
        if let Some(sname) = parse_struct_open(line) {
            in_struct = true;
            name = sname;
            fields.clear();
        }
    }

    defs
}

/// Build a set of known methods: (struct_name, method_name) → mangled function name.
fn build_method_map(impl_blocks: &[ImplBlock]) -> HashMap<(String, String), String> {
    let mut map = HashMap::new();
    for block in impl_blocks {
        for method in &block.methods {
            if !method.is_constructor {
                let mangled = format!("{}_{}", block.struct_name, method.name);
                map.insert(
                    (block.struct_name.clone(), method.name.clone()),
                    mangled,
                );
            }
        }
    }
    map
}

/// Try to transform a method call: `var.method(args)` → `StructName_method(&var, args)`
/// Returns Some(transformed_line) if this is a method call, None otherwise.
/// Handles standalone calls like `x.set_v(42)` and `x.get_v()`.
fn transform_method_call(
    code: &str,
    var_types: &HashMap<String, String>,
    method_map: &HashMap<(String, String), String>,
) -> Option<String> {
    let trimmed = code.trim();

    // Find `word.word(` pattern.
    let dot_pos = trimmed.find('.')?;
    let var_name = trimmed[..dot_pos].trim();
    if var_name.is_empty() || !var_name.chars().all(|c| is_ident(c)) {
        return None;
    }

    let after_dot = &trimmed[dot_pos + 1..];
    let paren_pos = after_dot.find('(')?;
    let method_name = after_dot[..paren_pos].trim();
    if method_name.is_empty() || !method_name.chars().all(|c| is_ident(c)) {
        return None;
    }

    // Skip .len() — that's a built-in.
    if method_name == "len" {
        return None;
    }

    // Look up the variable's struct type.
    let struct_type = var_types.get(var_name)?;

    // Look up the mangled function name.
    let key = (struct_type.clone(), method_name.to_string());
    let mangled_name = method_map.get(&key)?;

    // Extract the arguments from the parentheses.
    let close_paren = after_dot.rfind(')')?;
    let args_str = after_dot[paren_pos + 1..close_paren].trim();

    // Build the transformed call: `StructName_method(&var, args)`
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    if args_str.is_empty() {
        Some(format!("{}{}(&{})", indent, mangled_name, var_name))
    } else {
        Some(format!("{}{}(&{}, {})", indent, mangled_name, var_name, args_str))
    }
}

/// Extract a method call from the right side of an assignment: `x.get_v()`
/// Returns Some((var_name, method_name, args_str)) if found.
fn parse_method_call_expr(expr: &str) -> Option<(&str, &str, &str)> {
    let trimmed = expr.trim();
    let dot_pos = trimmed.find('.')?;
    let var_name = trimmed[..dot_pos].trim();
    if var_name.is_empty() || !var_name.chars().all(|c| is_ident(c)) {
        return None;
    }
    let after_dot = &trimmed[dot_pos + 1..];
    let paren_pos = after_dot.find('(')?;
    let method_name = after_dot[..paren_pos].trim();
    if method_name.is_empty() || !method_name.chars().all(|c| is_ident(c)) {
        return None;
    }
    if method_name == "len" { return None; }
    let close_paren = after_dot.rfind(')')?;
    let args_str = after_dot[paren_pos + 1..close_paren].trim();
    Some((var_name, method_name, args_str))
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
/// Transform `var++` → `inc var` and `var--` → `dec var`.
fn transform_increment(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    if let Some(var) = trimmed.strip_suffix("++") {
        let var = var.trim();
        if !var.is_empty() && !var.contains(' ') {
            return Some(format!("{}inc {}", indent, var));
        }
    }
    if let Some(var) = trimmed.strip_suffix("--") {
        let var = var.trim();
        if !var.is_empty() && !var.contains(' ') {
            return Some(format!("{}dec {}", indent, var));
        }
    }
    None
}

/// Transform compound assignments: `a += b` → `add a, b`, `a -= b` → `sub a, b`, etc.
/// Also handles memory operands: `[rbx] += val`.
fn transform_compound_assignment(code: &str) -> Option<String> {
    let trimmed = code.trim();
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let ops: &[(&str, &str)] = &[
        ("+=", "add"), ("-=", "sub"), ("*=", "imul"),
        ("&=", "and"), ("|=", "or"),  ("^=", "xor"),
    ];

    for &(op, instr) in ops {
        if let Some(pos) = trimmed.find(op) {
            // Make sure it's not `==`, `!=`, `<=`, `>=`
            if pos == 0 { continue; }
            let dest = trimmed[..pos].trim();
            let src = trimmed[pos + op.len()..].trim();
            if dest.is_empty() || src.is_empty() { continue; }

            // Memory operand [rbx] += val
            if dest.starts_with('[') && dest.ends_with(']') {
                let needs_size = src.parse::<i64>().is_ok();
                if needs_size {
                    return Some(format!("{}{} qword {}, {}", indent, instr, dest, src));
                }
                return Some(format!("{}{} {}, {}", indent, instr, dest, src));
            }

            return Some(format!("{}{} {}, {}", indent, instr, dest, src));
        }
    }
    None
}

/// Transform `panic("message")` → emit string, write to stderr, exit(1).
/// Returns (asm_code_lines, data_line_for_string) if matched.
fn transform_panic(code: &str, anon_counter: &mut usize) -> Option<(Vec<String>, String)> {
    let trimmed = code.trim();
    let indent_len = code.len() - code.trim_start().len();
    let indent = &code[..indent_len];

    let rest = trimmed.strip_prefix("panic(")?;
    let rest = rest.strip_suffix(')')?;
    let msg = rest.trim();

    // Extract string content.
    if (msg.starts_with('"') && msg.ends_with('"')) || (msg.starts_with('\'') && msg.ends_with('\'')) {
        let inner = &msg[1..msg.len()-1];
        let label = format!("__panic_str_{}", *anon_counter);
        *anon_counter += 1;

        let data_line = format!("{} db '{}', 10", label, inner);

        let len = inner.len() + 1; // +1 for newline
        let mut code_lines = Vec::new();
        // write(2, msg, len) — stderr
        code_lines.push(format!("{}mov rax, 1", indent));      // sys_write
        code_lines.push(format!("{}mov rdi, 2", indent));       // stderr
        code_lines.push(format!("{}mov rsi, {}", indent, label));
        code_lines.push(format!("{}mov rdx, {}", indent, len));
        code_lines.push(format!("{}syscall", indent));
        // exit(1)
        code_lines.push(format!("{}mov rax, 60", indent));     // sys_exit
        code_lines.push(format!("{}mov rdi, 1", indent));       // exit code 1
        code_lines.push(format!("{}syscall", indent));

        return Some((code_lines, data_line));
    }

    None
}

fn transform_assignment(code: &str) -> String {
    // Don't touch `==` comparisons.
    if code.contains("==") {
        return code.to_string();
    }

    // Handle compound assignments first: +=, -=, *=, etc.
    if let Some(result) = transform_compound_assignment(code) {
        return result;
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

        // Memory operand destination: `[rbx] = val`, `[rbx + 8] = val`,
        // `byte [rbx + N] = val`, `qword [rbx + N] = val`
        let is_mem_dest = dest.starts_with('[') && dest.ends_with(']')
            || dest.starts_with("byte [") || dest.starts_with("word [")
            || dest.starts_with("dword [") || dest.starts_with("qword [");
        if is_mem_dest {
            let rhs_val = rhs.trim_end();
            let rhs_clean = if rhs_val.starts_with('&') {
                format!("{}", &rhs_val[1..])
            } else {
                rhs_val.to_string()
            };

            // Check if RHS is also a memory operand → need temp register.
            let rhs_is_mem = rhs_clean.contains('[') && rhs_clean.contains(']');
            if rhs_is_mem {
                // Memory-to-memory: use r11 as temp.
                // Determine the size prefix for the temp load.
                let size_prefix = if rhs_clean.starts_with("byte ") { "byte " }
                else if rhs_clean.starts_with("word ") { "word " }
                else if rhs_clean.starts_with("dword ") { "dword " }
                else { "" };
                let rhs_mem = if size_prefix.is_empty() { &rhs_clean } else { rhs_clean[size_prefix.len()..].trim() };

                // For byte operations, use al (8-bit) for temp.
                // We use rax/al since r11 may be in use as a local variable.
                if size_prefix == "byte " || dest.starts_with("byte ") {
                    return format!(
                        "{}movzx rax, {}\n{}mov {}, al",
                        indent, rhs_clean, indent, dest
                    );
                }
                return format!(
                    "{}mov rax, {}\n{}mov {}, rax",
                    indent, rhs_mem, indent, dest
                );
            }

            // Use qword size hint for memory destinations with immediate values
            // to avoid ambiguous operand size in fasm.
            let needs_size = rhs_clean.parse::<i64>().is_ok();
            if needs_size && !dest.starts_with("byte ") && !dest.starts_with("word ")
                && !dest.starts_with("dword ") && !dest.starts_with("qword ") {
                return format!("{}mov qword {}, {}", indent, dest, rhs_clean);
            }
            return format!("{}mov {}, {}", indent, dest, rhs_clean);
        }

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

    // Try `name: type [= value]` first.
    if let Some(colon_pos) = rest.find(':') {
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
            return Some((name, var_type, value));
        } else {
            // No `=`, just `let name: type`
            let var_type = after_colon.trim().to_string();
            if var_type.is_empty() {
                return None;
            }
            return Some((name, var_type, String::new()));
        }
    }

    // Fallback: `let name = expr` (no type annotation → default u64).
    if let Some(eq_pos) = rest.find('=') {
        let name = rest[..eq_pos].trim().to_string();
        if name.is_empty() {
            return None;
        }
        let value = rest[eq_pos + 1..].trim().to_string();
        if value.is_empty() {
            return None;
        }
        return Some((name, "u64".to_string(), value));
    }

    None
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

/// Describes a function's parameter layout for fat-pointer &str support.
/// For each &str param, TWO register slots are consumed (ptr + len).
#[derive(Debug, Clone)]
struct FnSignature {
    /// Original param names in order.
    params: Vec<(String, String)>, // (name, type)
    /// True if any param is &str.
    has_str_params: bool,
}

/// Prescan source for function declarations and collect their signatures.
/// Also detects if a function uses `.len()` on its `&str` params.
fn prescan_fn_signatures(source: &str) -> HashMap<String, FnSignature> {
    let mut sigs = HashMap::new();
    let lines: Vec<&str> = source.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if let Some(rest) = trimmed.strip_prefix("fn ") {
            let rest = rest.trim_start();
            if let Some(name_end) = rest.find(|c: char| c == '(' || c.is_whitespace()) {
                let name = &rest[..name_end];
                let after_name = rest[name_end..].trim();
                if !name.is_empty()
                    && after_name.starts_with('(')
                    && after_name.contains(')')
                {
                    let paren_open = after_name.find('(').unwrap();
                    let paren_close = after_name.find(')').unwrap();
                    let args_str = after_name[paren_open + 1..paren_close].trim().to_string();
                    let mut params = Vec::new();
                    let mut has_str_params = false;
                    let mut str_param_names: Vec<String> = Vec::new();
                    if !args_str.is_empty() {
                        for arg in args_str.split(',') {
                            let arg = arg.trim();
                            let (arg_name, arg_type) = if let Some(colon) = arg.find(':') {
                                (arg[..colon].trim().to_string(), arg[colon + 1..].trim().to_string())
                            } else {
                                (arg.to_string(), String::new())
                            };
                            if arg_type == "&str" {
                                has_str_params = true;
                                str_param_names.push(arg_name.clone());
                            }
                            params.push((arg_name, arg_type));
                        }
                    }

                    // Scan function body for `.len()` usage on &str params.
                    let mut uses_len_on_str = false;
                    if has_str_params {
                        let mut j = i + 1;
                        let mut brace_depth = 1i32;
                        while j < lines.len() && brace_depth > 0 {
                            let bt = lines[j].trim();
                            for ch in bt.chars() {
                                match ch {
                                    '{' => brace_depth += 1,
                                    '}' => brace_depth -= 1,
                                    _ => {}
                                }
                            }
                            // Check for `param_name.len()`.
                            for pname in &str_param_names {
                                if bt.contains(&format!("{}.len()", pname)) {
                                    uses_len_on_str = true;
                                }
                            }
                            j += 1;
                        }
                    }

                    sigs.insert(name.to_string(), FnSignature {
                        params,
                        has_str_params: has_str_params && uses_len_on_str,
                    });
                }
            }
        }
        i += 1;
    }
    sigs
}

/// For a function with &str params, compute the register mapping.
/// Each &str param consumes 2 slots (ptr + len); other params consume 1.
/// Returns: Vec<(param_name, register, Option<len_register>)>
fn compute_fat_ptr_arg_map(sig: &FnSignature) -> Vec<(String, String, Option<String>)> {
    static FN_REGS: &[&str] = &["rdi", "rsi", "rdx", "r10", "r8", "r9"];
    let mut result = Vec::new();
    let mut reg_idx = 0;
    for (name, ty) in &sig.params {
        if reg_idx >= FN_REGS.len() { break; }
        if ty == "&str" {
            let ptr_reg = FN_REGS[reg_idx].to_string();
            reg_idx += 1;
            let len_reg = if reg_idx < FN_REGS.len() {
                let r = FN_REGS[reg_idx].to_string();
                reg_idx += 1;
                Some(r)
            } else {
                None
            };
            result.push((name.clone(), ptr_reg, len_reg));
        } else {
            result.push((name.clone(), FN_REGS[reg_idx].to_string(), None));
            reg_idx += 1;
        }
    }
    result
}

/// Expand call sites for functions with &str params (fat pointers).
/// `print(msg)` → `print(msg, __msg_len)` if `print` takes `&str`.
/// `print(new_line)` → `print(new_line, __new_line_len)` etc.
fn expand_fat_ptr_calls(
    line: &str,
    fn_signatures: &HashMap<String, FnSignature>,
    data_lines: &[String],
) -> String {
    let trimmed = line.trim();

    // Quick check: does this look like a function call?
    let paren_pos = match trimmed.find('(') {
        Some(p) => p,
        None => return line.to_string(),
    };
    let before = trimmed[..paren_pos].trim();
    if before.is_empty() || before.contains(' ') || !before.chars().all(|c| is_ident(c)) {
        return line.to_string();
    }

    // Check if the function has &str params.
    let sig = match fn_signatures.get(before) {
        Some(s) if s.has_str_params => s,
        _ => return line.to_string(),
    };

    // Find matching close paren.
    let close_pos = match trimmed.rfind(')') {
        Some(p) => p,
        None => return line.to_string(),
    };

    // Parse the arguments.
    let args_str = trimmed[paren_pos + 1..close_pos].trim();
    let args: Vec<&str> = if args_str.is_empty() {
        Vec::new()
    } else {
        args_str.split(',').map(|a| a.trim()).collect()
    };

    // Only expand if the number of caller args matches the original param count.
    // If the caller already passes more args (manual length passing), don't expand.
    if args.len() != sig.params.len() {
        return line.to_string();
    }

    // Build expanded args: for each &str param, insert a hidden length arg after it.
    let mut new_args: Vec<String> = Vec::new();
    let mut arg_idx = 0;
    for (_, param_ty) in &sig.params {
        if arg_idx >= args.len() { break; }
        let arg_val = args[arg_idx];
        new_args.push(arg_val.to_string());
        arg_idx += 1;

        if param_ty == "&str" {
            // Insert hidden length arg.
            // Check if arg is an address-of expression: `&name` → len = `__name_len`
            let base_name = if let Some(stripped) = arg_val.strip_prefix('&') {
                stripped.trim().to_string()
            } else {
                arg_val.to_string()
            };

            // The length constant is `__base_len` or we look for `base_len = $ - base`.
            let len_const = format!("__{}_len", base_name);

            // Check if a matching `= $ - base_name` exists in data_lines.
            let has_data_len = data_lines.iter().any(|dl| {
                let dt = dl.trim();
                // Pattern: `name = $ - base_name` or `__base_len = $ - base_name`
                dt.contains(&format!("= $ - {}", base_name))
            });

            if has_data_len {
                // Find the actual constant name from data_lines.
                let mut found_name = len_const.clone();
                for dl in data_lines {
                    let dt = dl.trim();
                    if dt.ends_with(&format!("= $ - {}", base_name)) || dt.contains(&format!("= $ - {}", base_name)) {
                        if let Some(eq_pos) = dt.find('=') {
                            found_name = dt[..eq_pos].trim().to_string();
                            break;
                        }
                    }
                }
                new_args.push(found_name);
            } else {
                // Generate automatic length constant name.
                // It doesn't exist yet — we'll auto-generate it after all data lines.
                new_args.push(len_const);
            }
        }
    }

    let indent_len = line.len() - line.trim_start().len();
    let indent = &line[..indent_len];
    let after_close = &trimmed[close_pos + 1..];

    format!("{}{}({}){}", indent, before, new_args.join(", "), after_close)
}

/// Parse array initializer: `[0; 1024]` → Some((fill_value, count))
fn parse_array_init(value: &str) -> Option<(String, usize)> {
    let trimmed = value.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return None;
    }
    let inner = &trimmed[1..trimmed.len() - 1]; // "0; 1024"
    let semi_pos = inner.find(';')?;
    let fill = inner[..semi_pos].trim().to_string();
    let count_str = inner[semi_pos + 1..].trim();
    let count: usize = count_str.parse().ok()?;
    if count == 0 { return None; }
    Some((fill, count))
}

/// Generate fasmg data line for an array declaration.
/// `let buf: [u8; 1024] = [0; 1024]` → `buf db 1024 dup(0)`
/// `let buf: [u8; 1024]` (no value) → `buf rb 1024`
fn emit_array_data(name: &str, arr: &ArrayType, raw_value: &str) -> String {
    if raw_value.is_empty() {
        // Uninitialized: reserve bytes
        let reserve = match arr.directive {
            "db" => "rb",
            "dw" => "rw",
            "dd" => "rd",
            "dq" => "rq",
            _ => "rb",
        };
        format!("{} {} {}", name, reserve, arr.count)
    } else if let Some((fill, _count)) = parse_array_init(raw_value) {
        // Initialized: `db N dup(fill)`
        if fill == "0" {
            format!("{} {} {} dup(0)", name, arr.directive, arr.count)
        } else {
            format!("{} {} {} dup({})", name, arr.directive, arr.count, fill)
        }
    } else {
        // Fallback: treat as reserve
        let reserve = match arr.directive {
            "db" => "rb",
            "dw" => "rw",
            "dd" => "rd",
            "dq" => "rq",
            _ => "rb",
        };
        format!("{} {} {}", name, reserve, arr.count)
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
    defines: &HashMap<String, String>,
) -> String {
    if struct_params.is_empty() {
        return line.to_string();
    }

    let mut result = line.to_string();
    for (reg, struct_name) in struct_params {
        if let Some(sdef) = struct_defs.iter().find(|s| s.name == *struct_name) {
            for field in &sdef.fields {
                if let Some(offset) = sdef.field_offset_with_defines(&field.name, defines) {
                    // Handle `__self_field[index]` first (collision-safe prefix from inject_methods).
                    let self_field_bracket = format!("__self_{}[", field.name);
                    if result.contains(&self_field_bracket) {
                        let elem_size = resolve_elem_size(&field.ty, defines);
                        loop {
                            let fb = format!("__self_{}[", field.name);
                            if let Some(start) = result.find(&fb) {
                                let after_bracket = start + fb.len();
                                if let Some(close_rel) = result[after_bracket..].find(']') {
                                    let close = after_bracket + close_rel;
                                    let idx_expr = result[after_bracket..close].trim().to_string();
                                    let replacement = if elem_size == 1 {
                                        if offset == 0 {
                                            format!("byte [{} + {}]", reg, idx_expr)
                                        } else {
                                            format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                        }
                                    } else {
                                        if offset == 0 {
                                            format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                        } else {
                                            format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                        }
                                    };
                                    result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }
                    }

                    // Handle `__self_field` → `[reg + offset]` (collision-safe field access).
                    let self_field = format!("__self_{}", field.name);
                    if find_keyword(&result, &self_field).is_some() {
                        let replacement = if offset == 0 {
                            format!("[{}]", reg)
                        } else {
                            format!("[{} + {}]", reg, offset)
                        };
                        result = word_replace(&result, &self_field, &replacement);
                    }

                    // Handle `reg.field[idx]` and `reg.field` patterns first.
                    // These survive when inject_methods couldn't resolve self.field
                    // (e.g. struct defined in a different file via `use`).
                    // Replace `reg.field[idx]` → `byte [reg + offset + idx]` (etc.)
                    // and `reg.field` → `[reg + offset]`.
                    let dot_field_bracket = format!("{}.{}[", reg, field.name);
                    while result.contains(&dot_field_bracket) {
                        let elem_size = resolve_elem_size(&field.ty, defines);
                        if let Some(start) = result.find(&dot_field_bracket) {
                            let after_bracket = start + dot_field_bracket.len();
                            if let Some(close_rel) = result[after_bracket..].find(']') {
                                let close = after_bracket + close_rel;
                                let idx_expr = result[after_bracket..close].trim().to_string();
                                let replacement = if elem_size == 1 {
                                    if offset == 0 {
                                        format!("byte [{} + {}]", reg, idx_expr)
                                    } else {
                                        format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                    }
                                } else {
                                    if offset == 0 {
                                        format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                    } else {
                                        format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                    }
                                };
                                result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }
                    // Handle `reg.field` (non-indexed dot access).
                    let dot_field = format!("{}.{}", reg, field.name);
                    if find_keyword(&result, &dot_field).is_some() {
                        let replacement = if offset == 0 {
                            format!("[{}]", reg)
                        } else {
                            format!("[{} + {}]", reg, offset)
                        };
                        result = word_replace(&result, &dot_field, &replacement);
                    }

                    // Also handle bare field name (for backward compatibility with
                    // non-method struct access via &StructType parameters, and
                    // non-colliding self.field names that inject_methods stripped to bare names).
                    // Only replace if the field name actually appears as a word.
                    if find_keyword(&result, &field.name).is_none() {
                        continue;
                    }

                    // Check if field is used with array indexing: `field[index]`
                    // For array fields, `field[idx]` → `[reg + offset + idx]` (for u8)
                    // or `[reg + offset + idx*elem_size]` (for wider types).
                    let field_bracket = format!("{}[", field.name);
                    if result.contains(&field_bracket) {
                        // Determine element size from field type.
                        let elem_size = resolve_elem_size(&field.ty, defines);

                        // Replace all occurrences of `field[idx]`
                        loop {
                            let fb = format!("{}[", field.name);
                            if let Some(start) = result.find(&fb) {
                                let after_bracket = start + fb.len();
                                if let Some(close_rel) = result[after_bracket..].find(']') {
                                    let close = after_bracket + close_rel;
                                    let idx_expr = result[after_bracket..close].trim().to_string();

                                    let replacement = if elem_size == 1 {
                                        if offset == 0 {
                                            format!("byte [{} + {}]", reg, idx_expr)
                                        } else {
                                            format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                        }
                                    } else {
                                        if offset == 0 {
                                            format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                        } else {
                                            format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                        }
                                    };

                                    result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                                } else {
                                    break;
                                }
                            } else {
                                break;
                            }
                        }

                        // Don't do the normal replacement for this field if we handled indexing.
                        if find_keyword(&result, &field.name).is_none() {
                            continue;
                        }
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

/// Check if a condition string contains `||` (logical OR).
/// Returns the two halves if so.
fn split_or_condition(cond: &str) -> Option<(String, String)> {
    if let Some(pos) = cond.find("||") {
        let left = cond[..pos].trim().to_string();
        let right = cond[pos + 2..].trim().to_string();
        if !left.is_empty() && !right.is_empty() {
            return Some((left, right));
        }
    }
    None
}

/// Check if a condition string contains `&&` (logical AND).
fn split_and_condition(cond: &str) -> Option<(String, String)> {
    if let Some(pos) = cond.find("&&") {
        let left = cond[..pos].trim().to_string();
        let right = cond[pos + 2..].trim().to_string();
        if !left.is_empty() && !right.is_empty() {
            return Some((left, right));
        }
    }
    None
}

/// Check if a comparison operand contains arithmetic (e.g. `self.length + size`).
/// Returns (left, op, right) of the arithmetic, or None if it's a simple value.
fn parse_arithmetic_operand(operand: &str) -> Option<(String, char, String)> {
    // Check for +, - in the operand (but not inside [] brackets and not at position 0).
    for &op_char in &['+', '-'] {
        let mut bracket_depth = 0i32;
        for (pos, ch) in operand.char_indices() {
            match ch {
                '[' => { bracket_depth += 1; }
                ']' => { bracket_depth -= 1; }
                _ => {}
            }
            if ch == op_char && pos > 0 && bracket_depth == 0 {
                // Make sure it's not part of `+=` or `-=`
                let next = operand.as_bytes().get(pos + 1);
                if next == Some(&b'=') { continue; }
                let prev = operand.as_bytes()[pos - 1];
                if prev == b'=' || prev == b'!' || prev == b'<' || prev == b'>' { continue; }
                let lhs = operand[..pos].trim().to_string();
                let rhs = operand[pos + 1..].trim().to_string();
                if !lhs.is_empty() && !rhs.is_empty() {
                    return Some((lhs, op_char, rhs));
                }
            }
        }
    }
    None
}

/// Emit code for a single comparison condition, handling arithmetic operands.
/// Returns the lines to push to code_lines (cmp + conditional jump).
fn emit_condition_code(
    cond_str: &str,
    indent: &str,
    jump_label: &str,
    invert: bool,
    next_label_fn: &mut dyn FnMut(&str) -> String,
) -> Vec<String> {
    let mut lines = Vec::new();

    if let Some((lhs, op, rhs)) = parse_condition(cond_str) {
        let jmp_instr = if invert { jump_for_inverse(&op) } else { jump_for_direct(&op) };

        // Check if LHS has arithmetic.
        if let Some((a_lhs, a_op, a_rhs)) = parse_arithmetic_operand(&lhs) {
            // Need a temp register. Use r11 (caller-saved, not used for args).
            let arith_instr = match a_op {
                '+' => "add",
                '-' => "sub",
                _ => "add",
            };
            lines.push(format!("{}mov r11, {}", indent, a_lhs));
            lines.push(format!("{}{} r11, {}", indent, arith_instr, a_rhs));
            lines.push(format!("{}cmp r11, {}", indent, rhs));
        } else {
            lines.push(format!("{}cmp {}, {}", indent, lhs, rhs));
        }
        lines.push(format!("{}{} {}", indent, jmp_instr, jump_label));
    } else {
        // Single value: test + jz/jnz
        let val_r = cond_str.to_string();
        if invert {
            lines.push(format!("{}test {}, {}", indent, val_r, val_r));
            lines.push(format!("{}jz {}", indent, jump_label));
        } else {
            lines.push(format!("{}test {}, {}", indent, val_r, val_r));
            lines.push(format!("{}jnz {}", indent, jump_label));
        }
    }

    lines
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
/// Find a character in a string, skipping characters inside `[]` brackets.
fn find_outside_brackets(s: &str, needle: char) -> Option<usize> {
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
fn find_str_outside_brackets(s: &str, needle: &str) -> Option<usize> {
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

fn transform_inline_expr(indent: &str, dest: &str, expr: &str) -> Option<String> {
    // Two-char operators first.
    let ops: &[(&str, &str)] = &[
        ("<<", "shl"), (">>", "shr"),
    ];
    for &(op, instr) in ops {
        if let Some(pos) = find_str_outside_brackets(expr, op) {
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
        if let Some(pos) = find_outside_brackets(expr, op_char) {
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
                return Some(format!(
                    "{}mov {}, {}\n{}{} {}, {}",
                    indent, dest, lhs, indent, instr, dest, rhs
                ));
            }
        }
    }

    // Division: `/` → uses idiv (rax / operand, result in rax, remainder in rdx).
    if let Some(pos) = find_outside_brackets(expr, '/') {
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
/// Result of transpiling a single .p file (without the format/segment wrapper).
#[derive(Default)]
struct TranspileResult {
    includes: Vec<String>,
    struct_defs: Vec<StructDef>,
    data_lines: Vec<String>,
    code_lines: Vec<String>,
    defines: HashMap<String, String>,
}

impl TranspileResult {
    /// Merge another result into this one (for recursive `use` of .p files).
    fn merge(&mut self, other: TranspileResult) {
        self.includes.extend(other.includes);
        // Add struct defs that aren't already defined (by name).
        for sd in other.struct_defs {
            if !self.struct_defs.iter().any(|s| s.name == sd.name) {
                self.struct_defs.push(sd);
            }
        }
        self.data_lines.extend(other.data_lines);
        self.code_lines.extend(other.code_lines);
        self.defines.extend(other.defines);
    }
}

///   1. `include` lines (from `use`)
///   2. `format ELF64 executable 3`
///   3. `segment readable writeable` + all non-function lines
///   4. `segment readable executable` + all function lines
fn process_file(content: &str) -> String {
    process_file_with_base(content, None)
}

/// Final-pass safety net: resolve any remaining `register.field[idx]` or `register.field`
/// patterns in emitted code lines. This catches cases where `replace_struct_fields` couldn't
/// run (e.g. struct not yet in struct_defs when method was processed, or cross-file edge cases).
/// Hardware register names: rax, rbx, rcx, rdx, rsi, rdi, rbp, rsp, r8-r15.
fn final_pass_resolve_struct_fields(
    line: &str,
    struct_defs: &[StructDef],
    defines: &HashMap<String, String>,
) -> String {
    const HW_REGS: &[&str] = &[
        "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "rbp", "rsp",
        "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
    ];

    let mut result = line.to_string();

    for sdef in struct_defs {
        for field in &sdef.fields {
            if let Some(offset) = sdef.field_offset_with_defines(&field.name, defines) {
                let elem_size = resolve_elem_size(&field.ty, defines);

                for reg in HW_REGS {
                    // Handle `reg.field[idx]`
                    let dot_field_bracket = format!("{}.{}[", reg, field.name);
                    while result.contains(&dot_field_bracket) {
                        if let Some(start) = result.find(&dot_field_bracket) {
                            let after_bracket = start + dot_field_bracket.len();
                            if let Some(close_rel) = result[after_bracket..].find(']') {
                                let close = after_bracket + close_rel;
                                let idx_expr = result[after_bracket..close].trim().to_string();
                                let replacement = if elem_size == 1 {
                                    if offset == 0 {
                                        format!("byte [{} + {}]", reg, idx_expr)
                                    } else {
                                        format!("byte [{} + {} + {}]", reg, offset, idx_expr)
                                    }
                                } else {
                                    if offset == 0 {
                                        format!("[{} + {}*{}]", reg, idx_expr, elem_size)
                                    } else {
                                        format!("[{} + {} + {}*{}]", reg, offset, idx_expr, elem_size)
                                    }
                                };
                                result = format!("{}{}{}", &result[..start], replacement, &result[close+1..]);
                            } else {
                                break;
                            }
                        } else {
                            break;
                        }
                    }

                    // Handle `reg.field` (non-indexed)
                    let dot_field = format!("{}.{}", reg, field.name);
                    if find_keyword(&result, &dot_field).is_some() {
                        let replacement = if offset == 0 {
                            format!("[{}]", reg)
                        } else {
                            format!("[{} + {}]", reg, offset)
                        };
                        result = word_replace(&result, &dot_field, &replacement);
                    }
                }
            }
        }
    }

    result
}

/// Pre-scan `use "file.p"` directives in `content` and collect struct definitions
/// and define constants from those files. This runs BEFORE inject_methods_as_functions
/// so that self.field resolution works for structs defined in other files.
fn prescan_use_files_for_structs(
    content: &str,
    source_dir: Option<&Path>,
    structs: &mut Vec<StructDef>,
    defines: &mut HashMap<String, String>,
) {
    for line in content.lines() {
        let trimmed = line.trim();
        // Match `use "file.p"` or `use 'file.p'`
        let path_str = if let Some(rest) = trimmed.strip_prefix("use ") {
            let rest = rest.trim();
            if (rest.starts_with('"') && rest.ends_with('"'))
                || (rest.starts_with('\'') && rest.ends_with('\''))
            {
                Some(&rest[1..rest.len() - 1])
            } else {
                None
            }
        } else {
            None
        };

        if let Some(path_str) = path_str {
            if !path_str.ends_with(".p") {
                continue;
            }
            // Resolve relative to source_dir.
            let resolved = if let Some(dir) = source_dir {
                dir.join(path_str)
            } else {
                PathBuf::from(path_str)
            };
            if let Ok(dep_content) = fs::read_to_string(&resolved) {
                // Collect defines from the included file.
                let dep_defines = collect_defines(&dep_content);
                // Merge defines so struct field types (e.g. [u8; MEMBOX_SIZE]) resolve.
                let mut merged_defines = defines.clone();
                merged_defines.extend(dep_defines.clone());
                defines.extend(dep_defines);
                // Scan for struct definitions using merged defines.
                let dep_structs = prescan_struct_defs_with_defines(&dep_content, &merged_defines);
                for sd in dep_structs {
                    if !structs.iter().any(|s| s.name == sd.name) {
                        structs.push(sd);
                    }
                }
                // Recursively scan use'd files in the dependency.
                let dep_dir = resolved.parent().map(|p| p.to_path_buf());
                prescan_use_files_for_structs(&dep_content, dep_dir.as_deref(), structs, defines);
            }
        }
    }
}

fn process_file_with_base(content: &str, source_dir: Option<&Path>) -> String {
    let mut already_included: HashSet<PathBuf> = HashSet::new();
    let result = process_file_inner(content, source_dir, &mut already_included);

    let mut out = String::new();

    // 1. Includes (only non-.p asm includes)
    for inc in &result.includes {
        out.push_str(inc);
        out.push('\n');
    }
    if !result.includes.is_empty() {
        out.push('\n');
    }

    // 2. Format
    out.push_str("format ELF64 executable 3\n");

    // 3. Struct definitions
    for sd in &result.struct_defs {
        out.push('\n');
        out.push_str(&sd.to_fasm_with_defines(&result.defines));
    }

    // 4. Data segment
    let has_data = result.data_lines.iter().any(|l| !l.trim().is_empty());
    if has_data {
        out.push_str("\nsegment readable writeable\n");
        for line in &result.data_lines {
            out.push_str(line);
            out.push('\n');
        }
    }

    // 5. Code segment
    if !result.code_lines.is_empty() {
        out.push_str("\nsegment readable executable\n");
        // Debug: show struct_defs available for final pass
        eprintln!("[final_pass] {} struct defs, {} defines available",
                  result.struct_defs.len(), result.defines.len());
        for sd in &result.struct_defs {
            eprintln!("[final_pass] struct '{}' fields: {:?}",
                      sd.name,
                      sd.fields.iter().map(|f| format!("{}:{}", f.name, f.ty)).collect::<Vec<_>>()
            );
        }
        for line in &result.code_lines {
            // Final-pass safety net: resolve any remaining `reg.field[idx]` or `reg.field`
            // patterns that survived earlier passes (e.g. cross-file struct access edge cases).
            let emitted = final_pass_resolve_struct_fields(line, &result.struct_defs, &result.defines);
            if emitted != *line {
                eprintln!("[final_pass] RESOLVED: '{}' → '{}'", line.trim(), emitted.trim());
            }
            out.push_str(&emitted);
            out.push('\n');
        }
    }

    out
}

fn process_file_inner(content: &str, source_dir: Option<&Path>, already_included: &mut HashSet<PathBuf>) -> TranspileResult {
    // ── Collect `define` constants before anything else ───────
    let mut defines = collect_defines(content);

    // ── Pre-scan struct definitions from `use`-d .p files ────
    // We need struct definitions from included files BEFORE inject_methods_as_functions,
    // so that `self.field` can be resolved even when the struct is in another file.
    let mut prescanned_structs = prescan_struct_defs_with_defines(content, &defines);
    prescan_use_files_for_structs(content, source_dir, &mut prescanned_structs, &mut defines);

    // ── Pre-process impl blocks ──────────────────────────────
    let (impl_blocks, content_without_impls) = parse_impl_blocks(content);
    let constructor_map = build_constructor_map(&impl_blocks);
    let method_map = build_method_map(&impl_blocks);
    // Inject methods as regular functions at the end of source.
    // Now prescanned_structs includes structs from `use`-d files,
    // so self.field → field replacement works for cross-file structs.
    let injected_methods = inject_methods_as_functions(&impl_blocks, &prescanned_structs);
    let full_content = format!("{}{}", content_without_impls, injected_methods);

    // Pre-scan function signatures for fat-pointer &str support.
    let fn_signatures = prescan_fn_signatures(&full_content);

    let mut includes: Vec<String> = Vec::new();
    let mut struct_defs: Vec<StructDef> = Vec::new();
    let mut data_lines: Vec<String> = Vec::new();
    let mut code_lines: Vec<String> = Vec::new();
    let mut in_function = false;
    let mut current_fn_name = String::new();
    let mut current_fn_saved_regs: usize = 0; // how many callee-saved regs were pushed
    let mut fn_code_start_idx: usize = 0; // index in code_lines where current fn starts
    let mut current_arg_map: Vec<(String, String)> = Vec::new();
    let mut current_local_map: Vec<(String, String)> = Vec::new();
    let mut local_var_count: usize = 0;

    // Track variable types for method dispatch.
    let mut var_types: HashMap<String, String> = HashMap::new();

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

    for line in full_content.lines() {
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
            if let Some(field) = parse_struct_field_with_defines(field_code, &defines) {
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
                                .and_then(|f| struct_field_directive_with_defines(&f.ty, &defines))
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
        let (raw_code_orig, raw_comment) = split_comment(line);
        // Strip trailing semicolons early so parse_let_decl and parse_len_method work.
        let raw_code = {
            let t = raw_code_orig.trim_end();
            if t.ends_with(';') {
                t.trim_end_matches(';')
            } else {
                raw_code_orig
            }
        };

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
                    // Track variable type for method dispatch.
                    var_types.insert(name.clone(), var_type.clone());
                    // Add struct instance to data segment.
                    data_lines.push(format!("{} {}", name, var_type));
                    continue;
                }
            }
        }

        // ── Constructor call without type: `let name = StructName.new()` ──
        if raw_trimmed.starts_with("let ") && raw_trimmed.contains(".new()") {
            // Parse: `let name = StructName.new()`
            if let Some(eq_pos) = raw_trimmed.find('=') {
                let var_name = raw_trimmed[4..eq_pos].trim();
                let rhs = raw_trimmed[eq_pos + 1..].trim();
                if rhs.ends_with(".new()") && !var_name.is_empty() && var_name.chars().all(|c| is_ident(c)) {
                    let ctor_struct = rhs.trim_end_matches(".new()");
                    if let Some(ctor_fields) = constructor_map.get(ctor_struct) {
                        let ctor_struct = ctor_struct.to_string();
                        let name = var_name.to_string();
                        // Track variable type.
                        var_types.insert(name.clone(), ctor_struct.clone());

                        // Emit initialized struct fields in data segment.
                        if let Some(sdef) = struct_defs.iter().find(|s| s.name == ctor_struct) {
                            for (field_name, field_value) in ctor_fields {
                                let directive = sdef.fields.iter()
                                    .find(|f| f.name == *field_name)
                                    .and_then(|f| struct_field_directive_with_defines(&f.ty, &defines))
                                    .map(|(d, _)| d)
                                    .unwrap_or("dq");

                                let value = field_value.trim();
                                if value.starts_with("&\"") || value.starts_with("&'") {
                                    let str_val = &value[1..];
                                    let label = format!("__anon_str_{}", anon_str_counter);
                                    anon_str_counter += 1;
                                    let str_data = format!("{} db {}",
                                                           label, double_to_single_quotes(str_val));
                                    data_lines.push(transform_data_types(&str_data));
                                    data_lines.push(format!("{}.{} {} {}",
                                                            name, field_name, directive, label));
                                } else {
                                    // Check if value is array init like [0; 1024]
                                    let emitted_value = convert_array_init_value(value, directive);
                                    data_lines.push(format!("{}.{} {} {}",
                                                            name, field_name, directive, emitted_value));
                                }
                            }
                        }

                        // If inside a function, also set up a register pointer.
                        if in_function {
                            let indent_len = line.len() - line.trim_start().len();
                            let indent = &line[..indent_len];
                            if local_var_count < LOCAL_VAR_REGS.len() {
                                let reg = LOCAL_VAR_REGS[local_var_count];
                                local_var_count += 1;
                                current_local_map.push((name.clone(), reg.to_string()));
                                let asgn = format!("{}{} = &{}", indent, reg, name);
                                let step1 = transform_assignment(&asgn);
                                let code_out = rename_registers(&step1);
                                if !code_out.trim().is_empty() {
                                    code_lines.push(code_out);
                                }
                            }
                        }
                        continue;
                    }
                }
            }
        }

        // ── Method call as value without type: `let val = x.get_v()` ──
        if raw_trimmed.starts_with("let ") && !raw_trimmed.contains(':') {
            if let Some(eq_pos) = raw_trimmed.find('=') {
                let var_name = raw_trimmed[4..eq_pos].trim();
                let rhs = raw_trimmed[eq_pos + 1..].trim();
                // Apply rename_args to the rhs (references to args/locals get renamed).
                let rhs_renamed = if !combined_map.is_empty() {
                    rename_args(rhs, &combined_map)
                } else {
                    rhs.to_string()
                };
                if let Some((obj_name, meth_name, args_str)) = parse_method_call_expr(&rhs_renamed) {
                    if let Some(stype) = var_types.get(obj_name) {
                        let key = (stype.clone(), meth_name.to_string());
                        if let Some(mangled) = method_map.get(&key) {
                            if in_function && !var_name.is_empty() && var_name.chars().all(|c| is_ident(c)) {
                                let indent_len = line.len() - line.trim_start().len();
                                let indent = &line[..indent_len];

                                let call_line = if args_str.is_empty() {
                                    format!("{}{}(&{})", indent, mangled, obj_name)
                                } else {
                                    format!("{}{}(&{}, {})", indent, mangled, obj_name, args_str)
                                };

                                let call_code = transform_call(&call_line);
                                for sub in call_code.split('\n') {
                                    if !sub.trim().is_empty() {
                                        let s = transform_assignment(sub);
                                        let renamed = rename_registers(&s);
                                        code_lines.push(renamed);
                                    }
                                }

                                // Allocate a register for the return value (rax).
                                if local_var_count < LOCAL_VAR_REGS.len() {
                                    let reg = LOCAL_VAR_REGS[local_var_count];
                                    local_var_count += 1;
                                    current_local_map.push((var_name.to_string(), reg.to_string()));
                                    let hw_reg = rename_registers(reg);
                                    code_lines.push(format!("{}mov {}, rax", indent, hw_reg));
                                }
                                continue;
                            }
                        }
                    }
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

            // ── Constructor call: `let x = A.new()` or `let x = StructName.new()` ──
            if raw_value.ends_with(".new()") {
                let dot_new = raw_value.trim_end_matches(".new()");
                if let Some(ctor_fields) = constructor_map.get(dot_new) {
                    let ctor_struct = dot_new.to_string();
                    // Track variable type.
                    var_types.insert(name.clone(), ctor_struct.clone());

                    // Emit struct instance in data segment.
                    // Remove the placeholder we'd normally push and instead emit
                    // initialized field data (like struct init with values).
                    if let Some(sdef) = struct_defs.iter().find(|s| s.name == ctor_struct) {
                        for (field_name, field_value) in ctor_fields {
                            let directive = sdef.fields.iter()
                                .find(|f| f.name == *field_name)
                                .and_then(|f| struct_field_directive_with_defines(&f.ty, &defines))
                                .map(|(d, _)| d)
                                .unwrap_or("dq");

                            // Handle string values with & prefix.
                            let value = field_value.trim();
                            if value.starts_with("&\"") || value.starts_with("&'") {
                                let str_val = &value[1..];
                                let label = format!("__anon_str_{}", anon_str_counter);
                                anon_str_counter += 1;
                                let str_data = format!("{} db {}", label,
                                                       double_to_single_quotes(str_val));
                                data_lines.push(transform_data_types(&str_data));
                                data_lines.push(format!("{}.{} {} {}", name, field_name, directive, label));
                            } else {
                                let emitted_value = convert_array_init_value(value, directive);
                                data_lines.push(format!("{}.{} {} {}", name, field_name, directive, emitted_value));
                            }
                        }
                    }

                    // If inside a function, also set up a register pointer.
                    if in_function {
                        let indent_len = line.len() - line.trim_start().len();
                        let indent = &line[..indent_len];
                        if local_var_count < LOCAL_VAR_REGS.len() {
                            let reg = LOCAL_VAR_REGS[local_var_count];
                            local_var_count += 1;
                            current_local_map.push((name.clone(), reg.to_string()));
                            let asgn = format!("{}{} = &{}", indent, reg, name);
                            let step1 = transform_assignment(&asgn);
                            let code_out = rename_registers(&step1);
                            if !code_out.trim().is_empty() {
                                code_lines.push(code_out);
                            }
                        }
                    }
                    continue;
                }
            }

            // ── Method call as value: `let val = x.get_v()` ──
            if let Some((obj_name, meth_name, args_str)) = parse_method_call_expr(&raw_value) {
                if let Some(stype) = var_types.get(obj_name) {
                    let key = (stype.clone(), meth_name.to_string());
                    if let Some(mangled) = method_map.get(&key) {
                        if in_function {
                            let indent_len = line.len() - line.trim_start().len();
                            let indent = &line[..indent_len];

                            // Build the method call with &obj as first arg.
                            let call_line = if args_str.is_empty() {
                                format!("{}{}(&{})", indent, mangled, obj_name)
                            } else {
                                format!("{}{}(&{}, {})", indent, mangled, obj_name, args_str)
                            };

                            // Process the call through transform_call.
                            let call_code = transform_call(&call_line);
                            for sub in call_code.split('\n') {
                                if !sub.trim().is_empty() {
                                    let s = transform_assignment(sub);
                                    let renamed = rename_registers(&s);
                                    code_lines.push(renamed);
                                }
                            }

                            // Allocate a register for the return value (rax).
                            if local_var_count < LOCAL_VAR_REGS.len() {
                                let reg = LOCAL_VAR_REGS[local_var_count];
                                local_var_count += 1;
                                current_local_map.push((name, reg.to_string()));
                                let hw_reg = rename_registers(reg);
                                code_lines.push(format!("{}mov {}, rax", indent, hw_reg));
                            }
                            continue;
                        }
                    }
                }
            }

            // ── Struct instantiation: `let s: StructName` ──
            // Always in data segment (structs live in memory).
            let is_struct = struct_defs.iter().any(|s| s.name == var_type);
            if is_struct {
                // Track variable type for method dispatch.
                var_types.insert(name.clone(), var_type.clone());
                data_lines.push(if comment_suffix.is_empty() {
                    format!("{} {}", name, var_type)
                } else {
                    format!("{} {}{}", name, var_type, comment_suffix)
                });
                continue;
            }

            // ── Array type: `let buf: [u8; 1024]` or `let buf: [u8; 1024] = [0; 1024]` ──
            // Always in data segment (arrays live in memory).
            if let Some(arr) = parse_array_type(&var_type) {
                let data_decl = emit_array_data(&name, &arr, &raw_value);
                data_lines.push(if comment_suffix.is_empty() {
                    data_decl
                } else {
                    format!("{}{}", data_decl, comment_suffix)
                });

                // If inside a function, allocate a register as pointer to the buffer.
                if in_function {
                    let indent_len = line.len() - line.trim_start().len();
                    let indent = &line[..indent_len];
                    if local_var_count < LOCAL_VAR_REGS.len() {
                        let reg = LOCAL_VAR_REGS[local_var_count];
                        local_var_count += 1;
                        current_local_map.push((name.clone(), reg.to_string()));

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
                }
                continue;
            }

            // `let name: type` without value and not a struct — skip.
            if raw_value.is_empty() {
                continue;
            }

            // ── `.len()` method: `msg.len()` → `$ - msg` or inline strlen ──
            if let Some(source) = parse_len_method(&raw_value) {
                // Check if `source` is a function parameter (rename it first).
                let renamed_source = if !combined_map.is_empty() {
                    let mut s = source.to_string();
                    for (pname, preg) in &combined_map {
                        if pname == source {
                            s = preg.clone();
                            break;
                        }
                    }
                    s
                } else {
                    source.to_string()
                };

                // Check if the renamed source is a register (function param).
                let is_register = ["rdi", "rsi", "rdx", "r10", "r8", "r9",
                    "rbx", "rbp", "r12", "r13", "r14", "r15"]
                    .contains(&renamed_source.as_str());

                if is_register && in_function {
                    // .len() on function parameter: emit inline strlen loop.
                    // Strings must be null-terminated for this to work.
                    let indent = "    ";
                    let label_id = code_lines.len(); // unique suffix
                    let start_label = format!(".strlen_start_{}", label_id);
                    let done_label = format!(".strlen_done_{}", label_id);

                    // Allocate a local register for `name` (the result).
                    // We use LOCAL_VAR_REGS for the plang name but convert to
                    // hardware register for emitting x86 instructions.
                    let (result_reg_hw, result_reg_plang) = if local_var_count < LOCAL_VAR_REGS.len() {
                        let plang_reg = LOCAL_VAR_REGS[local_var_count];
                        local_var_count += 1;
                        // Convert plang register name to hardware name.
                        let hw_reg = rename_registers(plang_reg);
                        current_local_map.push((name.clone(), plang_reg.to_string()));
                        (hw_reg, plang_reg.to_string())
                    } else {
                        // Fallback: use rcx (not ideal but works for simple cases).
                        current_local_map.push((name.clone(), "rcx".to_string()));
                        ("rcx".to_string(), "rcx".to_string())
                    };
                    let _ = result_reg_plang; // suppress unused warning

                    // Inline strlen: count bytes until null terminator.
                    code_lines.push(format!("{}xor {}, {}", indent, result_reg_hw, result_reg_hw));
                    code_lines.push(format!("{}:", start_label));
                    code_lines.push(format!("{}cmp byte [{} + {}], 0", indent, renamed_source, result_reg_hw));
                    code_lines.push(format!("{}je {}", indent, done_label));
                    code_lines.push(format!("{}inc {}", indent, result_reg_hw));
                    code_lines.push(format!("{}jmp {}", indent, start_label));
                    code_lines.push(format!("{}:", done_label));
                    continue;
                }

                // Not a function param — it's a data-segment label.
                // Emit compile-time constant: `name = $ - source`.
                // Add null terminator after length calc so inline strlen works.
                data_lines.push(if comment_suffix.is_empty() {
                    format!("{} = $ - {}", name, source)
                } else {
                    format!("{} = $ - {}{}", name, source, comment_suffix)
                });
                data_lines.push("db 0".to_string()); // null terminator
                continue;
            }

            // For the value part, apply rename_args and struct field replacement.
            let renamed_value = if !combined_map.is_empty() {
                rename_args(&raw_value, &combined_map)
            } else {
                raw_value.clone()
            };
            let renamed_value = if !current_struct_params.is_empty() {
                replace_struct_fields(&renamed_value, &current_struct_params, &struct_defs, &defines)
            } else {
                renamed_value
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

                        let hw_dest = rename_registers(reg);

                        // Try inline expression first: `let x = a + b`
                        if let Some(expr_code) = transform_inline_expr(indent, &hw_dest, &value) {
                            for sub in expr_code.split('\n') {
                                let trimmed_sub = sub.trim();
                                if trimmed_sub.is_empty() { continue; }
                                // Skip noop `mov X, X`
                                if trimmed_sub.starts_with("mov ") {
                                    let operands = &trimmed_sub[4..];
                                    if let Some(comma) = operands.find(',') {
                                        let d = operands[..comma].trim();
                                        let s = operands[comma+1..].trim();
                                        if d == s { continue; }
                                    }
                                }
                                let renamed = rename_registers(sub);
                                code_lines.push(renamed);
                            }
                        } else {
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
                // Auto-generate length constant for string literals
                // (used by fat-pointer &str param expansion).
                // Also add null terminator AFTER length calc so inline strlen works.
                if var_type == "str" {
                    let len_name = format!("__{}_len", name);
                    data_lines.push(format!("{} = $ - {}", len_name, name));
                    data_lines.push("db 0".to_string()); // null terminator
                }
            }
            continue;
        }

        // ── Control flow: loop, for, if/else if/else, match, break, continue ──
        // These must be handled BEFORE classify_line because `}` has
        // different meanings depending on context.

        // Apply rename_args and struct field replacement for condition parsing.
        let cf_line = if !combined_map.is_empty() {
            rename_args(raw_code, &combined_map)
        } else {
            raw_code.to_string()
        };
        let cf_line = if !current_struct_params.is_empty() {
            replace_struct_fields(&cf_line, &current_struct_params, &struct_defs, &defines)
        } else {
            cf_line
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
            let cond_str = cf_trimmed[3..cf_trimmed.len() - 1].trim().to_string();

            let else_label = next_label("else");
            let end_label = next_label("if_end");

            // Handle `||` (OR): if either condition is true → body.
            // For OR: jump TO body if first is true, check second, jump to else if false.
            if let Some((left_cond, right_cond)) = split_or_condition(&cond_str) {
                let left_r = rename_registers(&left_cond);
                let right_r = rename_registers(&right_cond);
                let body_label = next_label("or_body");

                // If left is true → jump to body
                let left_lines = emit_condition_code(&left_r, cf_indent, &body_label, false, &mut next_label);
                for l in left_lines { code_lines.push(l); }

                // If right is false → jump to else
                let right_lines = emit_condition_code(&right_r, cf_indent, &else_label, true, &mut next_label);
                for l in right_lines { code_lines.push(l); }

                code_lines.push(format!("{}:", body_label));
            } else if let Some((left_cond, right_cond)) = split_and_condition(&cond_str) {
                let left_r = rename_registers(&left_cond);
                let right_r = rename_registers(&right_cond);

                // If left is false → jump to else
                let left_lines = emit_condition_code(&left_r, cf_indent, &else_label, true, &mut next_label);
                for l in left_lines { code_lines.push(l); }

                // If right is false → jump to else
                let right_lines = emit_condition_code(&right_r, cf_indent, &else_label, true, &mut next_label);
                for l in right_lines { code_lines.push(l); }
            } else {
                let cond_r = rename_registers(&cond_str);
                let lines = emit_condition_code(&cond_r, cf_indent, &else_label, true, &mut next_label);
                for l in lines { code_lines.push(l); }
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
                let cond_str = cf_trimmed[start..cf_trimmed.len() - 1].trim().to_string();

                let new_else_label = next_label("else");

                if let Some((left_cond, right_cond)) = split_or_condition(&cond_str) {
                    let left_r = rename_registers(&left_cond);
                    let right_r = rename_registers(&right_cond);
                    let body_label = next_label("or_body");
                    let left_lines = emit_condition_code(&left_r, cf_indent, &body_label, false, &mut next_label);
                    for l in left_lines { code_lines.push(l); }
                    let right_lines = emit_condition_code(&right_r, cf_indent, &new_else_label, true, &mut next_label);
                    for l in right_lines { code_lines.push(l); }
                    code_lines.push(format!("{}:", body_label));
                } else {
                    let cond_r = rename_registers(&cond_str);
                    let lines = emit_condition_code(&cond_r, cf_indent, &new_else_label, true, &mut next_label);
                    for l in lines { code_lines.push(l); }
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

        // ── `panic("msg")` built-in ──
        if in_function && cf_trimmed.starts_with("panic(") && cf_trimmed.ends_with(')') {
            // Apply rename_args first so arg names resolve.
            let panic_line = if !combined_map.is_empty() {
                rename_args(line, &combined_map)
            } else {
                line.to_string()
            };
            // Apply struct field replacement.
            let panic_line = if !current_struct_params.is_empty() {
                replace_struct_fields(&panic_line, &current_struct_params, &struct_defs, &defines)
            } else {
                panic_line
            };
            if let Some((panic_code, panic_data)) = transform_panic(&panic_line, &mut anon_str_counter) {
                data_lines.push(panic_data);
                for pc in panic_code {
                    code_lines.push(pc);
                }
                continue;
            }
        }

        // ── `var++` / `var--` ──
        if in_function && (cf_trimmed.ends_with("++") || cf_trimmed.ends_with("--")) {
            let inc_line = if !combined_map.is_empty() {
                rename_args(line, &combined_map)
            } else {
                line.to_string()
            };
            let inc_line = if !current_struct_params.is_empty() {
                replace_struct_fields(&inc_line, &current_struct_params, &struct_defs, &defines)
            } else {
                inc_line
            };
            if let Some(inc_code) = transform_increment(&inc_line) {
                let renamed = rename_registers(&inc_code);
                code_lines.push(renamed);
                continue;
            }
        }

        // ── Compound assignments: `a += b`, `[mem] -= c`, etc. ──
        if in_function && (cf_trimmed.contains("+=") || cf_trimmed.contains("-=")
            || cf_trimmed.contains("*=") || cf_trimmed.contains("&=")
            || cf_trimmed.contains("|=") || cf_trimmed.contains("^="))
        {
            let ca_line = if !combined_map.is_empty() {
                rename_args(line, &combined_map)
            } else {
                line.to_string()
            };
            let ca_line = if !current_struct_params.is_empty() {
                replace_struct_fields(&ca_line, &current_struct_params, &struct_defs, &defines)
            } else {
                ca_line
            };
            if let Some(ca_code) = transform_compound_assignment(&ca_line) {
                let renamed = rename_registers(&ca_code);
                code_lines.push(renamed);
                continue;
            }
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

        // ── Method call FIRST (before rename_args): `x.method(args)` → `StructName_method(&x, args)` ──
        // Must happen before rename_args so var_types lookup works with original names.
        let line_before_rename = if !method_map.is_empty() {
            let (mc_code, mc_comment) = split_comment(line);
            if let Some(transformed) = transform_method_call(&mc_code, &var_types, &method_map) {
                if mc_comment.is_empty() {
                    transformed
                } else {
                    format!("{} ;{}", transformed, mc_comment)
                }
            } else {
                line.to_string()
            }
        } else {
            line.to_string()
        };

        // ── Normal line: apply rename_args, then struct field replacement, then classify ──
        let line_to_process = if !combined_map.is_empty() {
            rename_args(&line_before_rename, &combined_map)
        } else {
            line_before_rename
        };

        // Strip trailing semicolons (from C-style included sources).
        let line_to_process = {
            let t = line_to_process.trim_end();
            if t.ends_with(';') {
                t.trim_end_matches(';').to_string()
            } else {
                line_to_process
            }
        };

        // Replace bare struct field names with [register + offset] memory accesses.
        let line_to_process = if !current_struct_params.is_empty() {
            replace_struct_fields(&line_to_process, &current_struct_params, &struct_defs, &defines)
        } else {
            line_to_process
        };

        match classify_line(&line_to_process) {
            LineKind::Use(inc) => {
                // Extract the path from `include "path"` or `include 'path'`.
                let path_part = if inc.starts_with("include ") {
                    inc["include ".len()..].trim().to_string()
                } else {
                    inc.clone()
                };
                let unquoted = path_part.trim_matches(|c| c == '\'' || c == '"');

                // Resolve the absolute path of the included file.
                let resolved_path: Option<PathBuf> = if let Some(base) = source_dir {
                    let mut found = None;
                    let mut search_dir = Some(base);
                    while let Some(dir) = search_dir {
                        let candidate = dir.join(unquoted);
                        if candidate.exists() {
                            found = candidate.canonicalize().ok();
                            break;
                        }
                        search_dir = dir.parent();
                    }
                    found
                } else {
                    let p = Path::new(unquoted);
                    if p.exists() { p.canonicalize().ok() } else { None }
                };

                // Check if the file is a .p file → transpile and merge.
                let is_plang = unquoted.ends_with(".p");

                if is_plang {
                    if let Some(ref abs_path) = resolved_path {
                        // Deduplication: skip if already processed.
                        if already_included.contains(abs_path) {
                            // Skip duplicate .p include.
                        } else {
                            already_included.insert(abs_path.clone());
                            match fs::read_to_string(abs_path) {
                                Ok(dep_content) => {
                                    let dep_dir = abs_path.parent().map(|p| p.to_path_buf());
                                    let dep_result = process_file_inner(
                                        &dep_content,
                                        dep_dir.as_deref(),
                                        already_included,
                                    );
                                    // Merge: struct defs, data, code — but NOT format/segment headers.
                                    // Includes from deps are asm includes, pass them through.
                                    includes.extend(dep_result.includes);
                                    for sd in dep_result.struct_defs {
                                        if !struct_defs.iter().any(|s| s.name == sd.name) {
                                            struct_defs.push(sd);
                                        }
                                    }
                                    // Merge defines so cross-file struct field types
                                    // (e.g. [u8; MEMBOX_SIZE]) resolve correctly.
                                    defines.extend(dep_result.defines);
                                    data_lines.extend(dep_result.data_lines);
                                    code_lines.extend(dep_result.code_lines);
                                }
                                Err(e) => {
                                    eprintln!("Warning: could not read '{}': {}", abs_path.display(), e);
                                }
                            }
                        }
                    } else {
                        eprintln!("Warning: could not resolve plang file '{}'", unquoted);
                    }
                } else {
                    // Non-.p file: emit as `include` directive for fasmg.
                    if let Some(abs_path) = resolved_path {
                        includes.push(format!("include '{}'", abs_path.display()));
                    } else {
                        includes.push(format!("include '{}'", unquoted));
                    }
                }
            }
            LineKind::Dropped => {
                // silently removed
            }
            LineKind::FnOpen {
                header,
                comment,
                mut arg_map,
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
                fn_code_start_idx = code_lines.len();

                {
                }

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

                    // Update struct_params to use callee-saved registers too.
                    let mut new_struct_params = Vec::new();
                    for (reg, sname) in &current_struct_params {
                        // Find which arg index this register corresponds to.
                        let mut found = false;
                        for (i, fn_reg) in FN_ARG_REGS.iter().enumerate() {
                            if *fn_reg == reg.as_str() && i < n {
                                new_struct_params.push((CALLEE_SAVED_REGS[i].to_string(), sname.clone()));
                                found = true;
                                break;
                            }
                        }
                        if !found {
                            new_struct_params.push((reg.clone(), sname.clone()));
                        }
                    }
                    current_struct_params = new_struct_params;
                } else {
                    current_arg_map = arg_map;
                }
            }
            LineKind::FnClose => {
                in_function = false;
                // Emit pop + ret at the end of every function except main.
                if current_fn_name != "_start" {
                    if current_fn_saved_regs > 0 {
                        // Replace any `ret` in the function body with
                        // `jmp .{fn}_epilogue` so callee-saved pops happen.
                        let epilogue_label = format!(".{}_epilogue", current_fn_name);
                        for line in code_lines[fn_code_start_idx..].iter_mut() {
                            if line.trim() == "ret" {
                                let indent_len = line.len() - line.trim_start().len();
                                let indent = &line[..indent_len];
                                *line = format!("{}jmp {}", indent, epilogue_label);
                            }
                        }
                        code_lines.push(format!("{}:", epilogue_label));
                        for i in (0..current_fn_saved_regs).rev() {
                            code_lines.push(format!("    pop {}", CALLEE_SAVED_REGS[i]));
                        }
                        code_lines.push("    ret".to_string());
                    } else {
                        // No callee-saved regs — just ensure a ret at the end.
                        if let Some(last) = code_lines.last() {
                            if last.trim() != "ret" {
                                code_lines.push("    ret".to_string());
                            }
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

    // Auto-generate `__name_len = $ - name` + null terminator for string data labels
    // that don't already have a length constant. Insert right after the string line
    // so `$ - name` measures just the string bytes.
    {
        // Collect existing len constants to avoid duplicates.
        let existing_lens: HashSet<String> = data_lines.iter()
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
        for (idx, dl) in data_lines.iter().enumerate() {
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
            data_lines.insert(idx + 1, format!("{} = $ - {}", len_name, label));
            data_lines.insert(idx + 2, "db 0".to_string()); // null terminator
        }
    }

    TranspileResult {
        includes,
        struct_defs,
        data_lines,
        code_lines,
        defines,
    }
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
        eprintln!("plang transpiler v5 (field parse fix)");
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

    // Check output for unresolved struct field patterns and warn.
    let mut has_warnings = false;
    for (i, line) in output.lines().enumerate() {
        let trimmed = line.trim();
        // Detect patterns like `rbx.data[`, `r12.length` etc. — hardware register + dot + ident
        if let Some(dot_pos) = trimmed.find('.') {
            let before = &trimmed[..dot_pos];
            let last_word = before.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            let hw_regs = ["rax","rbx","rcx","rdx","rsi","rdi","rbp","rsp",
                "r8","r9","r10","r11","r12","r13","r14","r15"];
            if hw_regs.contains(&last_word) {
                let after = &trimmed[dot_pos+1..];
                let field_part: String = after.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                if !field_part.is_empty() {
                    eprintln!("WARNING: unresolved struct field access at line {}: {}", i + 1, trimmed);
                    has_warnings = true;
                }
            }
        }
    }
    if has_warnings {
        eprintln!("WARNING: Some struct field accesses were not resolved. This may cause fasmg errors.");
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
        // With callee-saved registers:
        // fd → r0 → rbx (first callee-saved)
        // hs → r1 → rbp (second callee-saved)
        // num_field (offset 0) → [rbp]
        // string_field (offset 8) → [rbp + 8]
        // os.write(fd, string_field, num_field):
        //   rdi=rbx, rsi=[rbp+8], rdx=[rbp]
        assert!(output.contains("mov rdx, [rbp]"), "rdx should get num_field from [rbp], got:\n{}", output);
        assert!(output.contains("mov rsi, [rbp + 8]"), "rsi should get string_field from [rbp + 8], got:\n{}", output);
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

        // print function: with callee-saved regs:
        // fd → rbx, hs → rbp. Fields: num_field=[rbp], string_field=[rbp+8]
        assert!(output.contains("mov rdx, [rbp]"), "rdx should get num_field, got:\n{}", output);
        assert!(output.contains("mov rsi, [rbp + 8]"), "rsi should get string_field, got:\n{}", output);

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

    // --- Static buffer / array type ---

    #[test]
    fn parse_array_type_basic() {
        let arr = parse_array_type("[u8; 1024]").unwrap();
        assert_eq!(arr.element_type, "u8");
        assert_eq!(arr.directive, "db");
        assert_eq!(arr.element_size, 1);
        assert_eq!(arr.count, 1024);
    }

    #[test]
    fn parse_array_type_u64() {
        let arr = parse_array_type("[u64; 16]").unwrap();
        assert_eq!(arr.element_type, "u64");
        assert_eq!(arr.directive, "dq");
        assert_eq!(arr.element_size, 8);
        assert_eq!(arr.count, 16);
    }

    #[test]
    fn parse_array_type_i32() {
        let arr = parse_array_type("[i32; 256]").unwrap();
        assert_eq!(arr.directive, "dd");
        assert_eq!(arr.element_size, 4);
        assert_eq!(arr.count, 256);
    }

    #[test]
    fn parse_array_type_invalid() {
        assert!(parse_array_type("u8").is_none());
        assert!(parse_array_type("[u8; 0]").is_none());
        assert!(parse_array_type("[string; 10]").is_none());
        assert!(parse_array_type("[u8]").is_none());
    }

    #[test]
    fn parse_array_init_basic() {
        let (fill, count) = parse_array_init("[0; 1024]").unwrap();
        assert_eq!(fill, "0");
        assert_eq!(count, 1024);
    }

    #[test]
    fn parse_array_init_nonzero() {
        let (fill, count) = parse_array_init("[0xFF; 512]").unwrap();
        assert_eq!(fill, "0xFF");
        assert_eq!(count, 512);
    }

    #[test]
    fn emit_array_data_zeroed() {
        let arr = parse_array_type("[u8; 1024]").unwrap();
        let result = emit_array_data("buf", &arr, "[0; 1024]");
        assert_eq!(result, "buf db 1024 dup(0)");
    }

    #[test]
    fn emit_array_data_no_value() {
        let arr = parse_array_type("[u8; 256]").unwrap();
        let result = emit_array_data("buf", &arr, "");
        assert_eq!(result, "buf rb 256");
    }

    #[test]
    fn emit_array_data_fill_value() {
        let arr = parse_array_type("[u16; 64]").unwrap();
        let result = emit_array_data("buf", &arr, "[0xFF; 64]");
        assert_eq!(result, "buf dw 64 dup(0xFF)");
    }

    #[test]
    fn global_array_let() {
        let input = "let buf: [u8; 1024] = [0; 1024]";
        let output = process_file(input);
        assert!(output.contains("buf db 1024 dup(0)"), "global array: {}", output);
    }

    #[test]
    fn global_array_no_value() {
        let input = "let buf: [u8; 256]";
        let output = process_file(input);
        assert!(output.contains("buf rb 256"), "global array no value: {}", output);
    }

    #[test]
    fn array_in_function() {
        let input = r#"fn main() {
    let buf: [u8; 512] = [0; 512]
    os.exit(0)
}"#;
        let output = process_file(input);
        assert!(output.contains("buf db 512 dup(0)"), "array in data: {}", output);
        // Should get a register pointing to the buffer
        assert!(output.contains("lea") || output.contains("mov"), "should load address: {}", output);
    }

    #[test]
    fn struct_with_array_field() {
        let input = r#"struct Buffer {
    data: [u8; 1024]
    len: u64
}"#;
        let output = process_file(input);
        assert!(output.contains("db 1024 dup ?"), "struct array field: {}", output);
        assert!(output.contains(".data db 1024 dup ?"), "named array field: {}", output);
        assert!(output.contains(".len dq ?"), "normal field after array: {}", output);
    }

    #[test]
    fn struct_field_directive_array() {
        let result = struct_field_directive("[u8; 128]");
        assert!(result.is_some());
        let (dir, size) = result.unwrap();
        assert_eq!(dir, "db");
        assert_eq!(size, 128);
    }

    #[test]
    fn struct_field_directive_array_u64() {
        let result = struct_field_directive("[u64; 10]");
        assert!(result.is_some());
        let (dir, size) = result.unwrap();
        assert_eq!(dir, "dq");
        assert_eq!(size, 80); // 8 * 10
    }

    // ─── Impl block tests ───

    #[test]
    fn impl_constructor_basic() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn new() {
        Point {
            x: 10
            y: 20
        }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
        let output = process_file(input);
        // Constructor should produce data segment entries.
        assert!(output.contains("p.x dq 10"), "should have p.x dq 10, got:\n{}", output);
        assert!(output.contains("p.y dq 20"), "should have p.y dq 20, got:\n{}", output);
    }

    #[test]
    fn impl_method_call_standalone() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn set_x(val: i64) {
        self.x = val
    }

    fn new() {
        Point {
            x: 0
            y: 0
        }
    }
}

let p = Point.new()

fn main() {
    p.set_x(42)
    os.exit(0)
}
";
        let output = process_file(input);
        // Should produce a call to the mangled method name.
        assert!(output.contains("call Point_set_x"), "should call Point_set_x, got:\n{}", output);
        // First arg should be address of p.
        assert!(output.contains("mov rdi, p"), "should mov rdi, p, got:\n{}", output);
        // Second arg should be 42.
        assert!(output.contains("mov rsi, 42"), "should mov rsi, 42, got:\n{}", output);
    }

    #[test]
    fn impl_method_call_as_value() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn get_x() {
        return self.x
    }

    fn new() {
        Point {
            x: 99
            y: 0
        }
    }
}

let p = Point.new()

fn main() {
    let v = p.get_x()
    os.exit(0)
}
";
        let output = process_file(input);
        // Should call the method and store result.
        assert!(output.contains("call Point_get_x"), "should call Point_get_x, got:\n{}", output);
        assert!(output.contains("mov rdi, p"), "should set rdi to p, got:\n{}", output);
        // Result stored from rax.
        assert!(output.contains("mov r8, rax"), "should mov result from rax, got:\n{}", output);
    }

    #[test]
    fn impl_method_body_field_read() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn get_x() {
        return self.x
    }

    fn new() {
        Point { x: 0  y: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
        let output = process_file(input);
        // Method body should read field via callee-saved register [rbx].
        assert!(output.contains("mov rax, [rbx]"), "get_x body should read [rbx], got:\n{}", output);
    }

    #[test]
    fn impl_method_body_field_write() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn set_x(val: i64) {
        self.x = val
    }

    fn new() {
        Point { x: 0  y: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
        let output = process_file(input);
        // Method body should write to field via callee-saved registers.
        // self → rbx, val → rbp. x at offset 0 → [rbx].
        assert!(output.contains("mov [rbx], rbp"), "set_x body should write [rbx], rbp, got:\n{}", output);
    }

    #[test]
    fn impl_epilogue_callee_saved() {
        let input = "\
struct Point {
    x: i64
}

impl Point {
    fn get_x() {
        return self.x
    }

    fn new() {
        Point { x: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
        let output = process_file(input);
        // Method should have epilogue with pop + ret.
        assert!(output.contains("push rbx"), "should push rbx, got:\n{}", output);
        assert!(output.contains(".Point_get_x_epilogue:"), "should have epilogue label, got:\n{}", output);
        assert!(output.contains("pop rbx"), "should pop rbx, got:\n{}", output);
    }

    #[test]
    fn impl_second_field_offset() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn get_y() {
        return self.y
    }

    fn new() {
        Point { x: 0  y: 0 }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
        let output = process_file(input);
        // y is second field at offset 8 → [rbx + 8].
        assert!(output.contains("[rbx + 8]"), "get_y should read [rbx + 8], got:\n{}", output);
    }

    #[test]
    fn impl_constructor_self_syntax() {
        let input = "\
struct Point {
    x: i64
    y: i64
}

impl Point {
    fn new() {
        Self {
            x: 5
            y: 15
        }
    }
}

let p = Point.new()

fn main() {
    os.exit(0)
}
";
        let output = process_file(input);
        // Self {} should work the same as Point {}.
        assert!(output.contains("p.x dq 5"), "should have p.x dq 5, got:\n{}", output);
        assert!(output.contains("p.y dq 15"), "should have p.y dq 15, got:\n{}", output);
    }

    #[test]
    fn impl_no_method_collision() {
        // Built-in .len() should still work and not be treated as a method call.
        let input = "\
struct Msg {
    text: &str
}

impl Msg {
    fn get_text() {
        return self.text
    }

    fn new() {
        Msg { text: &\"hi\" }
    }
}

let m = Msg.new()

fn main() {
    let s: str = \"hello\"
    let n = s.len()
    os.exit(0)
}
";
        let output = process_file(input);
        // .len() should produce a constant, not a method call.
        assert!(!output.contains("call Msg_len"), ".len() should not become a method call, got:\n{}", output);
    }

    #[test]
    fn impl_multiple_methods() {
        let input = "\
struct Counter {
    val: i64
}

impl Counter {
    fn get() {
        return self.val
    }

    fn set(v: i64) {
        self.val = v
    }

    fn new() {
        Counter { val: 0 }
    }
}

let c = Counter.new()

fn main() {
    c.set(100)
    let x = c.get()
    os.exit(0)
}
";
        let output = process_file(input);
        assert!(output.contains("call Counter_set"), "should call Counter_set, got:\n{}", output);
        assert!(output.contains("call Counter_get"), "should call Counter_get, got:\n{}", output);
        assert!(output.contains("c.val dq 0"), "should init c.val to 0, got:\n{}", output);
    }

    // ── Recursive .p file inclusion tests ──

    #[test]
    fn use_p_file_transpiles_inline() {
        use std::fs;
        use std::path::Path;
        let dir = Path::new("/tmp/plang_test_use_p");
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir.join("lib")).unwrap();

        // Create a .p dependency
        fs::write(dir.join("lib/helper.p"), r#"
fn helper() {
    syscall(60, 0)
}
"#).unwrap();

        // Create the main file
        let main_src = r#"use "lib/helper.p"

fn main() {
    helper()
}
"#;
        let output = process_file_with_base(main_src, Some(dir));
        // Should NOT contain `include`
        assert!(!output.contains("include"), "should not have include for .p files, got:\n{}", output);
        // Should contain the transpiled helper function
        assert!(output.contains("helper:"), "should contain helper function, got:\n{}", output);
        assert!(output.contains("syscall"), "should contain syscall from helper, got:\n{}", output);
        // Should contain _start from main
        assert!(output.contains("_start:"), "should contain _start, got:\n{}", output);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn use_p_file_deduplication() {
        use std::fs;
        use std::path::Path;
        let dir = Path::new("/tmp/plang_test_dedup");
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir).unwrap();

        fs::write(dir.join("dep.p"), r#"
let dep_msg: str = "dep"
fn dep_fn() {
    syscall(60, 0)
}
"#).unwrap();

        let main_src = r#"use "dep.p"
use "dep.p"
use "dep.p"

fn main() {
    dep_fn()
}
"#;
        let output = process_file_with_base(main_src, Some(dir));
        // dep_fn should appear exactly once
        let count = output.matches("dep_fn:").count();
        assert_eq!(count, 1, "dep_fn should appear exactly once, got {} in:\n{}", count, output);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn use_inc_file_stays_include() {
        // Non-.p files should still emit `include`
        let output = process_line("use 'macros.inc'");
        assert_eq!(output, "include 'macros.inc'");
    }

    #[test]
    fn use_p_recursive_import() {
        use std::fs;
        use std::path::Path;
        let dir = Path::new("/tmp/plang_test_recursive");
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir.join("lib")).unwrap();

        // base.p has no deps
        fs::write(dir.join("lib/base.p"), r#"
fn base_exit() {
    syscall(60, 0)
}
"#).unwrap();

        // mid.p depends on base.p
        fs::write(dir.join("lib/mid.p"), r#"use "base.p"

fn mid_fn() {
    base_exit()
}
"#).unwrap();

        // main uses mid.p and also base.p directly
        let main_src = r#"use "lib/mid.p"
use "lib/base.p"

fn main() {
    mid_fn()
}
"#;
        let output = process_file_with_base(main_src, Some(dir));
        assert!(!output.contains("include"), "no include for .p, got:\n{}", output);
        assert!(output.contains("base_exit:"), "should have base_exit, got:\n{}", output);
        assert!(output.contains("mid_fn:"), "should have mid_fn, got:\n{}", output);
        // base_exit only once despite being used by both mid.p and main
        let count = output.matches("base_exit:").count();
        assert_eq!(count, 1, "base_exit once, got {} in:\n{}", count, output);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn use_p_struct_merged() {
        use std::fs;
        use std::path::Path;
        let dir = Path::new("/tmp/plang_test_struct_merge");
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir).unwrap();

        fs::write(dir.join("types.p"), r#"
struct Vec2 {
    x: i64
    y: i64
}
"#).unwrap();

        let main_src = r#"use "types.p"

let pt: Vec2

fn main() {
    pt.x = 10
}
"#;
        let output = process_file_with_base(main_src, Some(dir));
        assert!(output.contains("struc Vec2"), "should have Vec2 struct def, got:\n{}", output);
        assert!(!output.contains("include"), "no include for .p, got:\n{}", output);
        let _ = fs::remove_dir_all(dir);
    }
}