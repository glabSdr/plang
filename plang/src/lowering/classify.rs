//! Line classification.
//!
//! Decides what a source line is (`use`, a dropped directive, the start or end of a
//! function, or an ordinary line) and applies the default translation to it.

use crate::data::transform_data_types;
use crate::lowering::assignment::transform_assignment;
use crate::lowering::calls::{transform_call, transform_return, transform_syscall};
use crate::registers::{rename_registers, FN_ARG_REGS};
use crate::text::split_comment;

/// What kind of source line this is.
pub enum LineKind {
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
pub fn classify_line(line: &str) -> LineKind {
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
