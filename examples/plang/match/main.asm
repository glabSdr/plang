format ELF64 executable 3

segment readable writeable
; `match`: block arms, single-line arms, a constant as a pattern and a default arm.

define MANY 100

one db 'one', 10
__one_len = $ - one
db 0
two db 'two', 10
__two_len = $ - two
db 0
many db 'many', 10
__many_len = $ - many
db 0
other db 'other', 10
__other_len = $ - other
db 0

; Print a zero-terminated string.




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
print_two:
    mov rdi, two
    call print
    ret
describe:
    push rbx
    mov rbx, rdi
        cmp rbx, 1
        jne .__match_arm_1_2
            mov rdi, one
            call print
        jmp .__match_end_1
.__match_arm_1_2:
        cmp rbx, 2
        jne .__match_arm_1_3
            call print_two
        jmp .__match_end_1
.__match_arm_1_3:
        cmp rbx, MANY
        jne .__match_arm_1_4
            mov rdi, many
            call print
        jmp .__match_end_1
.__match_arm_1_4:
            mov rdi, other
            call print
        jmp .__match_end_1
.__match_arm_1_5:
.__match_end_1:
.describe_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, 1
    call describe
    mov rdi, 2
    call describe
    mov rdi, 100
    call describe
    mov rdi, 7
    call describe
    mov rax, 60
    mov rdi, 0
    syscall
