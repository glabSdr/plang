//! `impl` blocks.
//!
//! Extracts `impl Name { ... }` blocks from the source, rewrites their methods as
//! ordinary functions named `Name_method` with a leading `self` argument, and builds
//! lookup tables for constructors (`new`) and methods.

use std::collections::HashMap;

use crate::structs::definitions::StructDef;
use crate::text::{is_ident, is_word_boundary, split_comment, word_replace};

/// A method defined inside an `impl` block.
#[derive(Clone, Debug)]
pub struct MethodDef {
    pub name: String,
    pub args: Vec<(String, String)>,  // explicit args (not including self)
    pub body: Vec<String>,
    pub is_constructor: bool,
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

                                    methods.push(MethodDef {
                                        name: method_name,
                                        args,
                                        body,
                                        is_constructor,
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

/// Convert the methods and constructors of impl blocks into regular function source lines.
/// Methods get mangled name `StructName_method` and implicit `self: &StructName` first arg.
/// `self.field` references in body are converted to `__self_field`,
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
            // Build argument list: self: &StructName, explicit_args...
            let mut all_args = vec![format!("self: &{}", block.struct_name)];
            for (aname, atype) in &method.args {
                if atype.is_empty() {
                    all_args.push(aname.clone());
                } else {
                    all_args.push(format!("{}: {}", aname, replace_self_type(atype, &block.struct_name)));
                }
            }

            let mangled_name = format!("{}_{}", block.struct_name, method.name);
            result.push_str(&format!(
                "fn {} ({}) {{\n",
                mangled_name,
                all_args.join(", ")
            ));

            let body = if method.is_constructor {
                normalize_constructor_literal(&method.body, &block.struct_name)
            } else {
                method.body.clone()
            };
            for body_line in &body {
                // `Self` is the struct itself, except in the literal of a constructor.
                let mut processed = if body_line == "Self {" {
                    body_line.clone()
                } else {
                    replace_self_type(body_line, &block.struct_name)
                };
                // Replace `self.field` → `__self_field`, a name that cannot collide with
                // arguments and locals.
                if let Some(sd) = sdef {
                    for field in &sd.fields {
                        // Whole words only: `self.size` is not a part of `self.size_of()`.
                        processed = word_replace(
                            &processed,
                            &format!("self.{}", field.name),
                            &format!("__self_{}", field.name),
                        );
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

            // The blank line ends up in the data segment; an unused constructor must not leave a trace.
            result.push_str(if method.is_constructor { "}\n" } else { "}\n\n" });
        }
    }

    result
}

/// Replace the word `Self` with the name of the struct, but not in quotes and comments.
fn replace_self_type(line: &str, struct_name: &str) -> String {
    let (code, _) = split_comment(line);
    let mut result = String::new();
    let mut quoted = None;
    let mut copied = 0;
    for (pos, ch) in code.char_indices() {
        match quoted {
            Some(open) if ch == open => quoted = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quoted = Some(ch),
            None if code[pos..].starts_with("Self") && is_word_boundary(code, pos, pos + 4) => {
                result.push_str(&line[copied..pos]);
                result.push_str(struct_name);
                copied = pos + 4;
            }
            None => {}
        }
    }
    result.push_str(&line[copied..]);
    result
}

/// Rewrite the literal of a constructor, `Name { ... }` or `Self { ... }`, so that it
/// always starts with the line `Self {` and has one field per line.
fn normalize_constructor_literal(body: &[String], struct_name: &str) -> Vec<String> {
    let mut lines = Vec::new();
    for line in body {
        let (code, _) = split_comment(line);
        let literal = code.trim().split_once('{')
            .filter(|(name, _)| name.trim() == "Self" || name.trim() == struct_name);
        let Some((_, rest)) = literal else {
            lines.push(line.clone());
            continue;
        };
        lines.push("Self {".to_string());
        let rest = rest.trim();
        if let Some(fields) = rest.strip_suffix('}') {
            lines.extend(split_literal_fields(fields));
            lines.push("}".to_string());
        }
    }
    lines
}

/// Split `x: 1, y: a + b  z: "t"` into its fields. The comma is optional: a field
/// starts at each `name:` outside quotes and brackets.
fn split_literal_fields(text: &str) -> Vec<String> {
    let mut starts = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for (pos, ch) in text.char_indices() {
        match (quote, ch) {
            (Some(open), _) if ch == open => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(ch),
            (None, '[' | '(') => depth += 1,
            (None, ']' | ')') => depth -= 1,
            (None, ':') if depth == 0 => {
                let before = text[..pos].trim_end();
                starts.push(before.trim_end_matches(is_ident).len());
            }
            _ => {}
        }
    }
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    starts.iter().zip(ends).map(|(&start, end)| text[start..end].trim().to_string()).collect()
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
