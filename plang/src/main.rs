//! Command line entry point of the plang transpiler.
//!
//! Usage: `plang input.p`. Reads the source, transpiles it and writes `input.asm`
//! next to it. Also warns about struct field accesses that were left unresolved.
//!
//! Modules, from low level to high level:
//! - `text`, `registers`, `types`, `data`: helpers and conventions
//! - `structs`: struct definitions, methods and field access
//! - `lowering`: translation of single statements
//! - `transpiler`: the main pass and the final output

mod data;
mod lowering;
mod registers;
mod structs;
mod text;
mod transpiler;
mod types;

#[cfg(test)]
mod tests;

use std::env;
use std::fs;
use std::path::Path;
use std::process;

use transpiler::output::process_file_with_base;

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
