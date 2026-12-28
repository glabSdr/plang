format ELF64 executable 3

struc Membox
    label .
    .length dq ?
    .size dq ?
    .data db 8 dup ?
end struc

segment readable writeable
; core/membox.p: one piece of memory that is divided into blocks.

; A block is known by its position in `data`. Blocks lie next to each other, so
; freeing one moves everything behind it.


new_line db 10
__new_line_len = $ - new_line
db 0






__panic_str_0 db 'Out of dynamic space!', 10
____panic_str_0_len = $ - __panic_str_0
db 0



__panic_str_1 db 'Out of dynamic space!', 10
____panic_str_1_len = $ - __panic_str_1
db 0



define MEMBOX_SIZE 8

used db ' used: '
__used_len = $ - used
db 0
digits db '0123456789'
__digits_len = $ - digits
db 0

; Fill a block with one letter.

; Print all bytes, a dot for a zero, and the number of bytes in use.

digits_dot db '.'
__digits_dot_len = $ - digits_dot
db 0

box Membox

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
    mov rsi, rbp
    call Membox_is_it_possible_to_alloc_or_panic
    mov rax, [rbx]
    add [rbx], rbp

    jmp .Membox_alloc_epilogue
.Membox_alloc_epilogue:
    pop rbp
    pop rbx
    ret
Membox_copy:
    push rbx
    push rbp
    push r12
    push r13
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r13, r10
.__loop_3:
    cmp r13, 0
    jne .__else_5
    jmp .__loop_end_4
.__else_5:
.__if_end_6:
    movzx rax, byte [rbx + 16 + r12]
    mov byte [rbx + 16 + rbp], al
    inc rbp
    inc r12
    dec r13
    jmp .__loop_3
.__loop_end_4:
.Membox_copy_epilogue:
    pop r13
    pop r12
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
    cmp r11, [rbx]
    jle .__else_7
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_1
    mov rdx, 22
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_7:
.__if_end_8:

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
    mov rsi, rbp
    mov rdx, r12
    call Membox_is_it_possible_to_free_or_panic

    ; Move the [rbx + 16] after the block to its place.
    mov r8, rbp
    mov r9, rbp
    add r9, r12
.__loop_9:
    cmp r9, [rbx]
    jl .__else_11
    jmp .__loop_end_10
.__else_11:
.__if_end_12:
    movzx rax, byte [rbx + 16 + r9]
    mov byte [rbx + 16 + r8], al
    inc r8
    inc r9
    jmp .__loop_9
.__loop_end_10:

    ; Clear the space that became free at the end.
.__loop_13:
    cmp r8, [rbx]
    jl .__else_15
    jmp .__loop_end_14
.__else_15:
.__if_end_16:
    mov byte [rbx + 16 + r8], 0
    inc r8
    jmp .__loop_13
.__loop_end_14:

    sub [rbx], r12
    jmp .Membox_free_epilogue
.Membox_free_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
fill:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r8, 0
.__for_1:
    cmp r8, rbp
    jge .__for_end_2
        mov rax, r12
        mov [box.data + rbx], al
        inc rbx
    inc r8
    jmp .__for_1
.__for_end_2:
.fill_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
show:
    mov r8, 0
.__for_3:
    cmp r8, MEMBOX_SIZE
    jge .__for_end_4
        movzx rax, byte [box.data + r8]
        cmp rax, 0
        jne .__else_5
            mov rax, 1
            mov rdi, 1
            mov rsi, digits_dot
            mov rdx, 1
            syscall
        jmp .__if_end_6
.__else_5:
            mov r9, box
            add r9, 16
            add r9, r8
            mov rax, 1
            mov rdi, 1
            mov rsi, r9
            mov rdx, 1
            syscall
.__if_end_6:
    inc r8
    jmp .__for_3
.__for_end_4:
    mov rdi, used
    call print
    mov r10, digits
    add r10, [box.length]
    mov rax, 1
    mov rdi, 1
    mov rsi, r10
    mov rdx, 1
    syscall
    mov rdi, new_line
    call print
    ret
entry _start
_start:
    mov rdi, box
    call Membox_new
    ; `alloc` returns the position of the block: 0, 2 and 5.
    mov rdi, box
    mov rsi, 2
    call Membox_alloc
    mov rdi, rax
    mov rsi, 2
    mov rdx, 'a'
    call fill
    mov rdi, box
    mov rsi, 3
    call Membox_alloc
    mov rdi, rax
    mov rsi, 3
    mov rdx, 'b'
    call fill
    mov rdi, box
    mov rsi, 1
    call Membox_alloc
    mov rdi, rax
    mov rsi, 1
    mov rdx, 'c'
    call fill
    call show

    ; Copy the first two bytes over the last two of the second block.
    mov rdi, box
    mov rsi, 3
    mov rdx, 0
    mov r10, 2
    call Membox_copy
    call show

    ; Free the first block. The others now begin at 0 and 3.
    mov rdi, box
    mov rsi, 0
    mov rdx, 2
    call Membox_free
    call show

    ; 4 bytes are used, so there is no space for 5 more.
    mov rdi, box
    mov rsi, 5
    call Membox_alloc
    call finish
Membox_new:
    push rbx
    mov rbx, rdi
    mov qword [rbx], 0
    mov rcx, MEMBOX_SIZE
    mov qword [rbx + 8], rcx
    mov rax, 0
    lea rdi, [rbx + 16]
    mov rcx, MEMBOX_SIZE
    rep stosb
.Membox_new_epilogue:
    pop rbx
    ret
