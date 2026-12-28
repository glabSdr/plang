//! `impl` blocks.
//!
//! Extracts `impl Name { ... }` blocks from the source, rewrites their methods as
//! ordinary functions named `Name_method` with a leading `self` argument, and builds
//! lookup tables for constructors (`new`) and methods.

use std::collections::HashMap;

use crate::structs::definitions::StructDef;
use crate::text::is_ident;

/// A method defined inside an `impl` block.
#[derive(Clone, Debug)]
pub struct MethodDef {
    pub name: String,
    pub args: Vec<(String, String)>,  // explicit args (not including self)
    pub body: Vec<String>,
    pub is_constructor: bool,
    /// For `new()` constructor: the struct literal fields parsed from body.
    pub constructor_fields: Vec<(String, String)>, // (field_name, value)
}

/// An `impl` block with methods for a struct.
#[derive(Clone, Debug)]
pub struct ImplBlock {
    pub struct_name: String,
    pub methods: Vec<MethodDef>,
}

/// Parse all `impl StructName { ... }` blocks from source.
/// Returns the blocks found and the source with impl blocks removed.
pub fn parse_impl_blocks(source: &str) -> (Vec<ImplBlock>, String) {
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
pub fn inject_methods_as_functions(impl_blocks: &[ImplBlock], struct_defs: &[StructDef]) -> String {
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

/// Build a map of StructName → constructor fields for `new()` methods.
pub fn build_constructor_map(impl_blocks: &[ImplBlock]) -> HashMap<String, Vec<(String, String)>> {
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

/// Build a set of known methods: (struct_name, method_name) → mangled function name.
pub fn build_method_map(impl_blocks: &[ImplBlock]) -> HashMap<(String, String), String> {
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
