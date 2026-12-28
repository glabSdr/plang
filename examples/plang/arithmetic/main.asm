format ELF64 executable 3

segment readable writeable
; Arithmetic: every operator, compound assignment, `++` and `--`.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_add db 'add:'
__t_add_len = $ - t_add
db 0
t_sub db 'sub:'
__t_sub_len = $ - t_sub
db 0
t_mul db 'mul:'
__t_mul_len = $ - t_mul
db 0
t_div db 'div:'
__t_div_len = $ - t_div
db 0
t_rem db 'rem:'
__t_rem_len = $ - t_rem
db 0
t_and db 'and:'
__t_and_len = $ - t_and
db 0
t_or db 'or:'
__t_or_len = $ - t_or
db 0
t_xor db 'xor:'
__t_xor_len = $ - t_xor
db 0
t_shl db 'shl:'
__t_shl_len = $ - t_shl
db 0
t_shr db 'shr:'
__t_shr_len = $ - t_shr
db 0
t_compound db 'compound:'
__t_compound_len = $ - t_compound
db 0
t_incdec db 'incdec:'
__t_incdec_len = $ - t_incdec
db 0

; Print a zero-terminated string.

; Print the name of a check and whether the value is the expected one.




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
operators:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, rbx
    add rax, rbp
    mov rdi, t_add
    mov rsi, rax
    mov rdx, 23
    call check
    mov rax, rbx
    sub rax, rbp
    mov rdi, t_sub
    mov rsi, rax
    mov rdx, 17
    call check
    mov rax, rbx
    imul rax, rbp
    mov rdi, t_mul
    mov rsi, rax
    mov rdx, 60
    call check
    mov rax, rbx
    xor rdx, rdx
    mov rcx, rbp
    idiv rcx
    mov rdi, t_div
    mov rsi, rax
    mov rdx, 6
    call check
    mov rax, rbx
    xor rdx, rdx
    mov rcx, rbp
    idiv rcx
    mov rax, rdx
    mov rdi, t_rem
    mov rsi, rax
    mov rdx, 2
    call check
    mov rax, rbx
    and rax, rbp
    mov rdi, t_and
    mov rsi, rax
    mov rdx, 0
    call check
    mov rax, rbx
    or rax, rbp
    mov rdi, t_or
    mov rsi, rax
    mov rdx, 23
    call check
    mov rax, rbx
    xor rax, 5
    mov rdi, t_xor
    mov rsi, rax
    mov rdx, 17
    call check
    mov rax, rbx
    shl rax, 2
    mov rdi, t_shl
    mov rsi, rax
    mov rdx, 80
    call check
    mov rax, rbx
    shr rax, 2
    mov rdi, t_shr
    mov rsi, rax
    mov rdx, 5
    call check
.operators_epilogue:
    pop rbp
    pop rbx
    ret
assignments:
    push rbx
    mov rbx, rdi
    ; 10, 15, 12, 120, 120, 121, 122
    mov r8, rbx
    add r8, 5
    sub r8, 3
    imul r8, rbx
    and r8, 127
    or r8, 1
    xor r8, 3
    mov rdi, t_compound
    mov rsi, r8
    mov rdx, 122
    call check

    inc rbx
    inc rbx
    dec rbx
    mov rdi, t_incdec
    mov rsi, rbx
    mov rdx, 11
    call check
.assignments_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, 20
    mov rsi, 3
    call operators
    mov rdi, 10
    call assignments
    mov rax, 60
    mov rdi, 0
    syscall
