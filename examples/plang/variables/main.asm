format ELF64 executable 3

segment readable writeable
; Variables: global data, constants, untyped `let` and local registers.

define LIMIT 40

ok db 'sum is 57', 10
__ok_len = $ - ok
db 0
wrong db 'sum is wrong', 10
__wrong_len = $ - wrong
db 0

small dw 2
count dq 5
total dq 7
; Data lines may also be written without `let`.
extra dq 3


segment readable executable
entry _start
_start:
    ; 40 + 5 + 7 + 3
    mov r8, LIMIT
    mov r9, [count]
    add r8, r9
    add r8, [total]
    add r8, [extra]

    ; Data narrower than 8 bytes is loaded with an explicit instruction.
    movzx rax, word [small]
    add r8, rax

    cmp r8, 57
    jne .__else_1
        mov rax, 1
        mov rdi, 1
        mov rsi, ok
        mov rdx, __ok_len
        syscall
    jmp .__if_end_2
.__else_1:
        mov rax, 1
        mov rdi, 1
        mov rsi, wrong
        mov rdx, __wrong_len
        syscall
.__if_end_2:
    mov rax, 60
    mov rdi, r8
    syscall
