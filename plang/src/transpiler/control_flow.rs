//! Control flow: `loop`, `for`, `if`/`else`, `match`, `break`, `continue`.
//!
//! Every block gets unique labels and is kept on a stack until its closing `}`.
//! Conditions are compiled to jumps over the block.

use super::Transpiler;
use crate::lowering::assignment::transform_assignment;
use crate::lowering::calls::transform_call;
use crate::lowering::conditions::{emit_compare, emit_condition_code, parse_range, split_and_condition, split_or_condition};
use crate::registers::rename_registers;

/// Tracks nested control flow blocks (loops, if/else, match, for).
#[derive(Clone, Debug)]
pub(super) enum ControlBlock {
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

impl Transpiler<'_> {
    /// Handle a control flow line. `code` is the trimmed line with names resolved.
    /// Returns false if the line is something else, including the `}` of a function.
    pub(super) fn handle_control_flow(&mut self, code: &str, indent: &str) -> bool {
        self.handle_break(code, indent)
            || self.handle_continue(code, indent)
            || self.handle_loop(code)
            || self.handle_for(code, indent)
            || self.handle_if(code, indent)
            || self.handle_else_if(code, indent)
            || self.handle_else(code, indent)
            || self.handle_match(code)
            || self.handle_match_arm(code, indent)
            || self.handle_closing_brace(code, indent)
    }

    /// `break`: jump behind the nearest loop.
    fn handle_break(&mut self, code: &str, indent: &str) -> bool {
        if code == "break" {
            // Find the nearest loop/for on the control stack.
            let mut found = false;
            for block in self.control_stack.iter().rev() {
                match block {
                    ControlBlock::Loop { end_label, .. } |
                    ControlBlock::For { end_label, .. } => {
                        self.code_lines.push(format!("{}jmp {}", indent, end_label));
                        found = true;
                        break;
                    }
                    _ => {}
                }
            }
            if !found {
                self.code_lines.push(format!("{}; ERROR: break outside loop", indent));
            }
            return true;
        }

        false
    }

    /// `continue`: jump to the next iteration of the nearest loop.
    fn handle_continue(&mut self, code: &str, indent: &str) -> bool {
        if code == "continue" {
            let mut found = false;
            for block in self.control_stack.iter().rev() {
                match block {
                    ControlBlock::Loop { start_label, .. } => {
                        self.code_lines.push(format!("{}jmp {}", indent, start_label));
                        found = true;
                        break;
                    }
                    ControlBlock::For { start_label, counter_reg, .. } => {
                        // Increment counter, then jump to loop start (cmp).
                        self.code_lines.push(format!("{}inc {}", indent, counter_reg));
                        self.code_lines.push(format!("{}jmp {}", indent, start_label));
                        found = true;
                        break;
                    }
                    _ => {}
                }
            }
            if !found {
                self.code_lines.push(format!("{}; ERROR: continue outside loop", indent));
            }
            return true;
        }

        false
    }

    /// `loop {`
    fn handle_loop(&mut self, code: &str) -> bool {
        if code == "loop {" || code.starts_with("loop {") {
            let start_label = self.next_label("loop");
            let end_label = self.next_label("loop_end");
            self.code_lines.push(format!("{}:", start_label));
            self.control_stack.push(ControlBlock::Loop {
                start_label,
                end_label,
            });
            return true;
        }

        false
    }

    /// `for x in a..b {`
    fn handle_for(&mut self, code: &str, indent: &str) -> bool {
        if code.starts_with("for ") && code.ends_with('{') {
            // Parse: `for VAR in RANGE {`
            let body = &code[4..code.len() - 1].trim();
            if let Some(in_pos) = body.find(" in ") {
                let var_name = body[..in_pos].trim();
                let range_expr = body[in_pos + 4..].trim();

                if let Some((range_start, range_end, inclusive)) = parse_range(range_expr) {
                    let start_label = self.next_label("for");
                    let end_label = self.next_label("for_end");

                    // Allocate a register for the loop counter.
                    let counter_hw_reg = match self.allocate_local(var_name) {
                        Some(reg) => rename_registers(reg),
                        None => "rcx".to_string(), // fallback
                    };

                    // Initialize counter: `mov counter, start`
                    let start_val = rename_registers(&range_start);
                    self.code_lines.push(format!("{}mov {}, {}", indent, counter_hw_reg, start_val));

                    // Loop start label.
                    self.code_lines.push(format!("{}:", start_label));

                    // Compare and branch.
                    let end_val = rename_registers(&range_end);
                    if inclusive {
                        // for x in a..=b → exit when x > b
                        self.code_lines.push(format!("{}cmp {}, {}", indent, counter_hw_reg, end_val));
                        self.code_lines.push(format!("{}jg {}", indent, end_label));
                    } else {
                        // for x in a..b → exit when x >= b
                        self.code_lines.push(format!("{}cmp {}, {}", indent, counter_hw_reg, end_val));
                        self.code_lines.push(format!("{}jge {}", indent, end_label));
                    }

                    self.control_stack.push(ControlBlock::For {
                        start_label,
                        end_label,
                        counter_reg: counter_hw_reg,
                    });
                    return true;
                }
            }
        }

        false
    }

    /// `if condition {`
    fn handle_if(&mut self, code: &str, indent: &str) -> bool {
        if code.starts_with("if ") && code.ends_with('{') {
            let cond_str = code[3..code.len() - 1].trim().to_string();

            let else_label = self.next_label("else");
            let end_label = self.next_label("if_end");

            // Handle `||` (OR): if either condition is true → body.
            // For OR: jump TO body if first is true, check second, jump to else if false.
            if let Some((left_cond, right_cond)) = split_or_condition(&cond_str) {
                let left_r = rename_registers(&left_cond);
                let right_r = rename_registers(&right_cond);
                let body_label = self.next_label("or_body");

                // If left is true → jump to body
                let left_lines = emit_condition_code(&left_r, indent, &body_label, false);
                for l in left_lines { self.code_lines.push(l); }

                // If right is false → jump to else
                let right_lines = emit_condition_code(&right_r, indent, &else_label, true);
                for l in right_lines { self.code_lines.push(l); }

                self.code_lines.push(format!("{}:", body_label));
            } else if let Some((left_cond, right_cond)) = split_and_condition(&cond_str) {
                let left_r = rename_registers(&left_cond);
                let right_r = rename_registers(&right_cond);

                // If left is false → jump to else
                let left_lines = emit_condition_code(&left_r, indent, &else_label, true);
                for l in left_lines { self.code_lines.push(l); }

                // If right is false → jump to else
                let right_lines = emit_condition_code(&right_r, indent, &else_label, true);
                for l in right_lines { self.code_lines.push(l); }
            } else {
                let cond_r = rename_registers(&cond_str);
                let lines = emit_condition_code(&cond_r, indent, &else_label, true);
                for l in lines { self.code_lines.push(l); }
            }

            self.control_stack.push(ControlBlock::If {
                else_label,
                end_label,
            });
            return true;
        }

        false
    }

    /// `} else if condition {`
    fn handle_else_if(&mut self, code: &str, indent: &str) -> bool {
        if (code.starts_with("} else if ") || code.starts_with("}else if "))
            && code.ends_with('{')
        {
            // Close previous if/else-if block.
            if let Some(ControlBlock::If { else_label, end_label }) = self.control_stack.last().cloned() {
                // Jump over the else branch (from previous true block).
                self.code_lines.push(format!("{}jmp {}", indent, end_label));
                // Else label for the previous condition.
                self.code_lines.push(format!("{}:", else_label));

                // Parse new condition.
                let start = if code.starts_with("}else") {
                    "}else if ".len()
                } else {
                    "} else if ".len()
                };
                let cond_str = code[start..code.len() - 1].trim().to_string();

                let new_else_label = self.next_label("else");

                if let Some((left_cond, right_cond)) = split_or_condition(&cond_str) {
                    let left_r = rename_registers(&left_cond);
                    let right_r = rename_registers(&right_cond);
                    let body_label = self.next_label("or_body");
                    let left_lines = emit_condition_code(&left_r, indent, &body_label, false);
                    for l in left_lines { self.code_lines.push(l); }
                    let right_lines = emit_condition_code(&right_r, indent, &new_else_label, true);
                    for l in right_lines { self.code_lines.push(l); }
                    self.code_lines.push(format!("{}:", body_label));
                } else {
                    let cond_r = rename_registers(&cond_str);
                    let lines = emit_condition_code(&cond_r, indent, &new_else_label, true);
                    for l in lines { self.code_lines.push(l); }
                }

                // Update the control block.
                self.control_stack.pop();
                self.control_stack.push(ControlBlock::If {
                    else_label: new_else_label,
                    end_label,
                });
            }
            return true;
        }

        false
    }

    /// `} else {`
    fn handle_else(&mut self, code: &str, indent: &str) -> bool {
        if code == "} else {" || code == "}else{" || code == "} else{" {
            if let Some(ControlBlock::If { else_label, end_label }) = self.control_stack.last().cloned() {
                // Jump over else block.
                self.code_lines.push(format!("{}jmp {}", indent, end_label));
                // Else label.
                self.code_lines.push(format!("{}:", else_label));

                // Replace with a block that only has end_label (no more else).
                self.control_stack.pop();
                self.control_stack.push(ControlBlock::If {
                    else_label: String::new(), // no more else
                    end_label,
                });
            }
            return true;
        }

        false
    }

    /// `match expr {`
    fn handle_match(&mut self, code: &str) -> bool {
        if code.starts_with("match ") && code.ends_with('{') {
            let expr = code[6..code.len() - 1].trim().to_string();
            let end_label = self.next_label("match_end");
            // Extract the unique counter from the end_label (e.g., ".__match_end_7" → 7)
            let mid = end_label.rsplit('_').next().and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);

            self.control_stack.push(ControlBlock::Match {
                value_expr: rename_registers(&expr),
                end_label,
                arm_counter: 0,
                match_id: mid,
            });
            self.in_match_body = true;
            return true;
        }

        false
    }

    /// Match arm: `pattern => {` or `pattern => statement`.
    fn handle_match_arm(&mut self, code: &str, indent: &str) -> bool {
        if self.in_match_body && !self.match_arm_open {
            // Look for `=>` to identify match arms.
            if let Some(arrow_pos) = code.find("=>") {
                let pattern = code[..arrow_pos].trim();
                let body_part = code[arrow_pos + 2..].trim();

                if let Some(ControlBlock::Match { value_expr, end_label, arm_counter, match_id }) =
                    self.control_stack.last_mut()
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
                        self.code_lines.extend(emit_compare(indent, &val, &pat_r));
                        self.code_lines.push(format!("{}jne {}", indent, next_arm_label));
                    }

                    if body_part == "{" {
                        // Multi-line arm: `pattern => {`
                        self.match_arm_open = true;
                    } else if !body_part.is_empty() {
                        // Single-line arm: `pattern => statement`
                        let stmt = body_part.trim_end_matches(',');
                        let processed = rename_registers(stmt);
                        let step1 = transform_assignment(&processed);
                        let step2 = transform_call(&step1);
                        let code_out = rename_registers(&step2);
                        self.code_lines.push(format!("    {}{}", indent, code_out));
                        self.code_lines.push(format!("{}jmp {}", indent, end));
                        // Next arm label after this arm's code.
                        if pattern != "_" {
                            self.code_lines.push(format!("{}:", next_arm_label));
                        }
                    }
                    // For multi-line arms, next_arm_label is emitted on `}`
                }
                return true;
            }
        }

        false
    }

    /// Closing `}` of a match arm or a control flow block.
    fn handle_closing_brace(&mut self, code: &str, indent: &str) -> bool {
        if code == "}" {
            // Check if this closes a match arm.
            if self.match_arm_open {
                self.match_arm_open = false;
                // Jump to end of match after this arm's body.
                if let Some(ControlBlock::Match { end_label, arm_counter, match_id, .. }) = self.control_stack.last() {
                    self.code_lines.push(format!("{}jmp {}", indent, end_label));
                    // Emit next arm label so the next arm can be jumped to.
                    let next_label = format!(".__match_arm_{}_{}", match_id, arm_counter + 1);
                    self.code_lines.push(format!("{}:", next_label));
                }
                return true;
            }

            // Check if this closes a control flow block.
            if let Some(block) = self.control_stack.last().cloned() {
                match block {
                    ControlBlock::Loop { start_label, end_label } => {
                        self.code_lines.push(format!("{}jmp {}", indent, start_label));
                        self.code_lines.push(format!("{}:", end_label));
                        self.control_stack.pop();
                        return true;
                    }
                    ControlBlock::For { start_label, end_label, counter_reg } => {
                        // Increment counter and jump back.
                        self.code_lines.push(format!("{}inc {}", indent, counter_reg));
                        self.code_lines.push(format!("{}jmp {}", indent, start_label));
                        self.code_lines.push(format!("{}:", end_label));
                        self.control_stack.pop();
                        return true;
                    }
                    ControlBlock::If { else_label, end_label } => {
                        if !else_label.is_empty() {
                            // No else block was provided; else_label = end_label.
                            self.code_lines.push(format!("{}:", else_label));
                        }
                        self.code_lines.push(format!("{}:", end_label));
                        self.control_stack.pop();
                        return true;
                    }
                    ControlBlock::Match { end_label, .. } => {
                        self.code_lines.push(format!("{}:", end_label));
                        self.control_stack.pop();
                        self.in_match_body = false;
                        return true;
                    }
                }
            }
            // If not part of control flow, fall through to normal `}` handling
            // (function close).
        }

        false
    }
}
