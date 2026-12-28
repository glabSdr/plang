//! Function prologue and epilogue.
//!
//! Opening a function resets the per-function state and moves the arguments into
//! callee-saved registers, so that nested calls and system calls do not destroy them.
//! Closing it restores those registers and guarantees a final `ret`.

use super::{RenameMap, Transpiler};
use crate::registers::{rename_registers, CALLEE_SAVED_REGS, FN_ARG_REGS};

impl Transpiler<'_> {
    /// Start a function: emit its label and save the arguments.
    pub(super) fn open_function(
        &mut self,
        header: String,
        comment: String,
        arg_map: RenameMap,
        struct_params: Vec<(String, String)>,
    ) {
        self.in_function = true;
        // Extract function name from header (e.g. "greet:" or "entry _start\n_start:")
        self.current_fn_name = header.split(':').next()
            .unwrap_or("")
            .split('\n').last()
            .unwrap_or("")
            .trim()
            .to_string();
        self.fn_code_start_idx = self.code_lines.len();

        // Filter struct_params to only include known struct types.
        self.current_struct_params = struct_params
            .iter()
            .filter(|(_, sname)| self.shared.struct_defs.iter().any(|s| s.name == *sname))
            .cloned()
            .collect();
        self.current_local_map.clear();
        self.local_var_count = 0;
        self.code_lines.push(format!("{}{}", header, comment));

        // For non-main functions with arguments, save args in callee-saved regs.
        // This prevents syscalls/calls inside the function from clobbering args.
        self.current_fn_saved_regs = 0;
        if self.current_fn_name != "_start" && !arg_map.is_empty() {
            let n = arg_map.len().min(CALLEE_SAVED_REGS.len());
            self.current_fn_saved_regs = n;
            for i in 0..n {
                let callee_reg = CALLEE_SAVED_REGS[i];
                // Push to save original value of callee-saved reg.
                self.code_lines.push(format!("    push {}", callee_reg));
            }
            // Map arg names to callee-saved regs and copy values.
            let mut new_arg_map = Vec::new();
            for (i, (arg_name, _caller_reg)) in arg_map.iter().enumerate() {
                if i >= n { break; }
                let callee_reg = CALLEE_SAVED_REGS[i];
                let caller_x86 = rename_registers(FN_ARG_REGS[i]);
                self.code_lines.push(format!("    mov {}, {}", callee_reg, caller_x86));
                // Map argument name to the CALLEE-SAVED register name.
                new_arg_map.push((arg_name.clone(), callee_reg.to_string()));
            }
            self.current_arg_map = new_arg_map;

            // Update struct_params to use callee-saved registers too.
            let mut new_struct_params = Vec::new();
            for (reg, sname) in &self.current_struct_params {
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
            self.current_struct_params = new_struct_params;
        } else {
            self.current_arg_map = arg_map;
        }
    }

    /// Finish a function: restore saved registers and return.
    pub(super) fn close_function(&mut self) {
        let constructor = self.closing_constructor();
        self.in_function = false;
        // Emit pop + ret at the end of every function except main.
        if self.current_fn_name != "_start" {
            if self.current_fn_saved_regs > 0 {
                // Replace any `ret` in the function body with
                // `jmp .{fn}_epilogue` so callee-saved pops happen.
                let epilogue_label = format!(".{}_epilogue", self.current_fn_name);
                for line in self.code_lines[self.fn_code_start_idx..].iter_mut() {
                    if line.trim() == "ret" {
                        let indent_len = line.len() - line.trim_start().len();
                        let indent = &line[..indent_len];
                        *line = format!("{}jmp {}", indent, epilogue_label);
                    }
                }
                self.code_lines.push(format!("{}:", epilogue_label));
                self.emit_instance_removal();
                for i in (0..self.current_fn_saved_regs).rev() {
                    self.code_lines.push(format!("    pop {}", CALLEE_SAVED_REGS[i]));
                }
                self.code_lines.push("    ret".to_string());
            } else {
                // No callee-saved regs — just ensure a ret at the end.
                if let Some(last) = self.code_lines.last() {
                    if last.trim() != "ret" {
                        self.code_lines.push("    ret".to_string());
                    }
                }
            }
        }
        if let Some(struct_name) = constructor {
            self.collect_constructor(struct_name);
        }
        self.current_arg_map.clear();
        self.current_local_map.clear();
        self.current_struct_params.clear();
        self.current_struct_locals.clear();
        self.destroyed_objects.clear();
        self.current_fn_saved_regs = 0;
        self.local_var_count = 0;
    }
}
