format ELF64 executable 3

segment readable writeable
; Functions: six arguments, one and two return values, recursion.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_six db 'six:'
__t_six_len = $ - t_six
db 0
t_quotient db 'quotient:'
__t_quotient_len = $ - t_quotient
db 0
t_remainder db 'remainder:'
__t_remainder_len = $ - t_remainder
db 0
t_larger db 'larger:'
__t_larger_len = $ - t_larger
db 0
t_factorial db 'factorial:'
__t_factorial_len = $ - t_factorial
db 0

; Print a zero-terminated string.

; Print the name of a check and whether the value is the expected one.


; Two results: the quotient in `rax`, the remainder in `rdx`.


; Named arguments keep their values across calls, so recursion is safe.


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
sum_six:
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r13, r10
    mov r14, r8
    mov r15, r9
    mov rax, rbx
    add rax, rbp
    add rax, r12
    add rax, r13
    add rax, r14
    add rax, r15
.sum_six_epilogue:
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
divide:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, rbx
    xor rdx, rdx
    mov rcx, rbp
    idiv rcx
    mov r8, rax
    mov rax, rbx
    xor rdx, rdx
    mov rcx, rbp
    idiv rcx
    mov r9, rdx
        mov rax, r8
        mov rdx, r9
    jmp .divide_epilogue
.divide_epilogue:
    pop rbp
    pop rbx
    ret
larger:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    cmp rbx, rbp
    jle .__else_3
            mov rax, rbx
        jmp .larger_epilogue
.__else_3:
.__if_end_4:
        mov rax, rbp
    jmp .larger_epilogue
.larger_epilogue:
    pop rbp
    pop rbx
    ret
factorial:
    push rbx
    mov rbx, rdi
    cmp rbx, 1
    jg .__else_5
            mov rax, 1
        jmp .factorial_epilogue
.__else_5:
.__if_end_6:
    mov rax, rbx
    sub rax, 1
    mov rdi, rax
    call factorial
    imul rax, rbx
.factorial_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, 1
    mov rsi, 2
    mov rdx, 3
    mov r10, 4
    mov r8, 5
    mov r9, 6
    call sum_six
    mov rdi, t_six
    mov rsi, rax
    mov rdx, 21
    call check

    mov rdi, 17
    mov rsi, 5
    call divide
    push rdx                   ; save the second result across the call
    mov rdi, t_quotient
    mov rsi, rax
    mov rdx, 3
    call check
    pop rdx
    mov rdi, t_remainder
    mov rsi, rdx
    mov rdx, 2
    call check

    mov rdi, 4
    mov rsi, 9
    call larger
    mov rdi, t_larger
    mov rsi, rax
    mov rdx, 9
    call check

    mov rdi, 10
    call factorial
    mov rdi, t_factorial
    mov rsi, rax
    mov rdx, 3628800
    call check
    mov rax, 60
    mov rdi, 0
    syscall
