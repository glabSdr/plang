format ELF64 executable 3

struc Membox
    label .
    .length dq ?
    .size dq ?
    .data db 10 dup ?
end struc

struc DynamicSpace
    label .
    .map dq 10 dup ?
    .sizes dq 10 dup ?
    .length dq ?
    .first_free dq ?
end struc

segment readable writeable

new_line db 10
__new_line_len = $ - new_line
db 0






__panic_str_0 db 'Out of dynamic space!', 10
____panic_str_0_len = $ - __panic_str_0
db 0


__panic_str_1 db 'Out of dynamic space!', 10
____panic_str_1_len = $ - __panic_str_1
db 0



membox Membox


;    fn is_it_possible_to_get (i: i64) {
;        if i > DynamicSpaceMaxNumber {
;            panic("Out of dynamic space max number")
;        }

;        return
;    }

;    fn get_or_panic(i: u64) {
;        is_it_possible_to_get(i)
;        rax = self.map[i]
;        if rax == -1 {
;            panic("Tried to get free area")
;        }

;        rdx = self.sizes[i]
;        return rax, rdx
;    }

;    fn remove_or_panic(i64) {
;        is_it_possible_to_get(i)
;        rax = self.map[i]
;        if rax == -1 {
;            panic("Tried to get free area")
;        }
;        self.map[i] = -1

;        rdx = self.sizes[i]
;        self.sizes[i] = 0

;        return rax, rdx
;    }

;    fn free(i: u64) {
;        r8, r9 remove_or_panic()
;        let size: i64 = r9
;        membox.free(r8, r9)

;        i++
;        loop {
;            if self.map[i] == -1 {
;                continue
;            }

;            self.map[i] -= size

;            i++
;            if i == self.first_free {
;                break
;            }
;        }
;    }
;}

;use "./plang/core/table_core.p"

define MEMBOX_SIZE 10
define DynamicSpaceMaxNumber 10


segment readable executable
print:
    push rbx
    mov rbx, rdi
    xor r8, r8
.strlen_start_3:
    cmp byte [rbx + r8], 0
    je .strlen_done_3
    inc r8
    jmp .strlen_start_3
.strlen_done_3:
    mov rax, 1
    mov rdi, 1
    mov rsi, rbx
    mov rdx, r8
    syscall
.print_epilogue:
    pop rbx
    ret
println:
    push rbx
    mov rbx, rdi
    mov rdi, rbx
    call print
    mov rdi, new_line
    call print
.println_epilogue:
    pop rbx
    ret
finish:
    mov rax, 60
    mov rdi, 0
    syscall
    ret
panic:
    push rbx
    mov rbx, rdi
    mov rdi, rbx
    call println
    mov rax, 60
    mov rdi, 1
    syscall
.panic_epilogue:
    pop rbx
    ret
Membox_is_it_possible_to_alloc_or_panic:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov r11, [rbx]
    add r11, rbp
    cmp r11, [rbx + 8]
    jle .__else_1
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_0
    mov rdx, 22
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_1:
.__if_end_2:

    jmp .Membox_is_it_possible_to_alloc_or_panic_epilogue
.Membox_is_it_possible_to_alloc_or_panic_epilogue:
    pop rbp
    pop rbx
    ret
Membox_alloc:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbx
    call Membox_is_it_possible_to_alloc_or_panic
    mov rax, [rbx]
    add [rbx], rbp

    jmp .Membox_alloc_epilogue
.Membox_alloc_epilogue:
    pop rbp
    pop rbx
    ret
Membox_is_it_possible_to_free_or_panic:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r11, rbp
    add r11, r12
    cmp r11, [rbx + 8]
    jg .__or_body_5
    cmp r12, [rbx]
    jle .__else_3
.__or_body_5:
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_1
    mov rdx, 22
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_3:
.__if_end_4:

    jmp .Membox_is_it_possible_to_free_or_panic_epilogue
.Membox_is_it_possible_to_free_or_panic_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
Membox_free:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov rdi, rbx
    call Membox_is_it_possible_to_free_or_panic
    mov r8, rbp
    add r8, r12
    mov r9, rbp
    mov r10, r8
    add r10, 1
.__loop_6:
    movzx rax, byte [rbx + 16 + r10]
    mov byte [rbx + 16 + r9], al

    inc r9
    inc r10

    cmp r10, [rbx]
    jne .__else_8
    jmp .__loop_end_7
.__else_8:
.__if_end_9:
    jmp .__loop_6
.__loop_end_7:

    mov r11, [rbx]
    sub r11, r8
    cmp r11, r12
    jge .__else_10
.__loop_12:
    inc r9
    mov byte [rbx + 16 + r9], 0
    cmp r9, r8
    jne .__else_14
    jmp .__loop_end_13
.__else_14:
.__if_end_15:
    jmp .__loop_12
.__loop_end_13:
.__else_10:
.__if_end_11:

    sub [rbx], r12
    jmp .Membox_free_epilogue
.Membox_free_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
DynamicSpace_alloc:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, membox
    mov rsi, rbp
    call Membox_alloc
    mov r8, rax
    mov r9, [rbx + 168]
    mov [rbx + r9*8], r8

    add qword [rbx + 168], 1

        mov rax, r9
    jmp .DynamicSpace_alloc_epilogue
.DynamicSpace_alloc_epilogue:
    pop rbp
    pop rbx
    ret
entry _start
_start:
    call finish
