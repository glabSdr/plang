format ELF64 executable 3

segment readable writeable
; Memory: arrays, pointers, sizes and copying.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_total db 'total:'
__t_total_len = $ - t_total
db 0
t_last db 'last:'
__t_last_len = $ - t_last
db 0
t_ones db 'ones:'
__t_ones_len = $ - t_ones
db 0

numbers rq 5
ones dq 3 dup(1)
source db 'copied text', 10
__source_len = $ - source
db 0
target rb 16

; Print a zero-terminated string.

; Print the name of a check and whether the value is the expected one.

; Write 0, 10, 20, ... to `count` numbers starting at `p`.


; Copy single bytes. The copy goes through `rax`.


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
check:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov rdi, rbx
    call print
    cmp rbp, r12
    jne .__else_1
        mov rdi, ok
        call print
    jmp .__if_end_2
.__else_1:
        mov rdi, wrong
        call print
.__if_end_2:
.check_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
fill:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov r8, 0
    mov r9, 0
.__for_3:
    cmp r9, rbp
    jge .__for_end_4
        mov [rbx], r8
        add r8, 10
        add rbx, 8
    inc r9
    jmp .__for_3
.__for_end_4:
.fill_epilogue:
    pop rbp
    pop rbx
    ret
sum:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, 0
    mov r8, 0
.__for_5:
    cmp r8, rbp
    jge .__for_end_6
        add rax, [rbx]
        add rbx, 8
    inc r8
    jmp .__for_5
.__for_end_6:
.sum_epilogue:
    pop rbp
    pop rbx
    ret
copy_bytes:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r8, 0
.__for_7:
    cmp r8, r12
    jge .__for_end_8
        movzx rax, byte [rbp]
        mov byte [rbx], al
        inc rbx
        inc rbp
    inc r8
    jmp .__for_7
.__for_end_8:
.copy_bytes_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
entry _start
_start:
    mov rdi, numbers
    mov rsi, 5
    call fill
    mov rdi, numbers
    mov rsi, 5
    call sum
    mov rdi, t_total
    mov rsi, rax
    mov rdx, 100
    call check

    mov rax, [numbers + 32]
    mov rdi, t_last
    mov rsi, rax
    mov rdx, 40
    call check

    mov rdi, ones
    mov rsi, 3
    call sum
    mov rdi, t_ones
    mov rsi, rax
    mov rdx, 3
    call check

    mov rdi, target
    mov rsi, source
    mov rdx, __source_len
    call copy_bytes
    mov byte [target], 'C'
    mov rax, 1
    mov rdi, 1
    mov rsi, target
    mov rdx, __source_len
    syscall
    mov rax, 60
    mov rdi, 0
    syscall
