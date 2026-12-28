format ELF64 executable 3

segment readable writeable
; Inline assembly: any fasm2 instruction can be used next to plang code.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_bits db 'bits:'
__t_bits_len = $ - t_bits
db 0
t_smaller db 'smaller:'
__t_smaller_len = $ - t_smaller
db 0
t_quotient db 'quotient:'
__t_quotient_len = $ - t_quotient
db 0
t_vector db 'vector:'
__t_vector_len = $ - t_vector
db 0

left dq 2 dup(30)
right dq 2 dup(12)

; Print a zero-terminated string.

; Print the name of a check and whether the value is the expected one.

; Names of arguments and plang registers work inside instructions.


; Signed division: `cqo` extends the sign, which `/` does not do.

; SSE2: add two pairs of numbers, then both halves of the result.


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
count_bits:
    push rbx
    mov rbx, rdi
    popcnt rax, rbx
.count_bits_epilogue:
    pop rbx
    ret
smaller:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, rbx
    cmp rbx, rbp
    cmovg rax, rbp
.smaller_epilogue:
    pop rbp
    pop rbx
    ret
divide_signed:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, rbx
    cqo
    idiv rbp
.divide_signed_epilogue:
    pop rbp
    pop rbx
    ret
add_vectors:
    movdqu xmm0, xword [left]
    movdqu xmm1, xword [right]
    paddq xmm0, xmm1
    movhlps xmm1, xmm0
    paddq xmm0, xmm1
    movq rax, xmm0
    ret
entry _start
_start:
    mov rdi, 255
    call count_bits
    mov rdi, t_bits
    mov rsi, rax
    mov rdx, 8
    call check
    mov rdi, 9
    mov rsi, 4
    call smaller
    mov rdi, t_smaller
    mov rsi, rax
    mov rdx, 4
    call check
    mov rdi, -7
    mov rsi, 2
    call divide_signed
    mov rdi, t_quotient
    mov rsi, rax
    mov rdx, -3
    call check
    call add_vectors
    mov rdi, t_vector
    mov rsi, rax
    mov rdx, 84
    call check
    mov rax, 60
    mov rdi, 0
    syscall
