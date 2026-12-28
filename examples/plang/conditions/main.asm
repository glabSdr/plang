format ELF64 executable 3

struc Limits
    label .
    .low dq ?
    .high dq ?
end struc

segment readable writeable
; Conditions: `if`, `else if`, `else`, `||`, `&&`, arithmetic and truth tests.

negative db 'negative', 10
__negative_len = $ - negative
db 0
zero db 'zero', 10
__zero_len = $ - zero
db 0
small db 'small', 10
__small_len = $ - small
db 0
large db 'large', 10
__large_len = $ - large
db 0
edge db 'edge', 10
__edge_len = $ - edge
db 0
inside db 'inside', 10
__inside_len = $ - inside
db 0
close db 'close', 10
__close_len = $ - close
db 0
nonzero db 'nonzero', 10
__nonzero_len = $ - nonzero
db 0

; Print a zero-terminated string.




limits Limits

; Fields can be compared with constants, values and other fields.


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
describe:
    push rbx
    mov rbx, rdi
    cmp rbx, 0
    jge .__else_1
        mov rdi, negative
        call print
    jmp .__if_end_2
.__else_1:
    cmp rbx, 0
    jne .__else_3
        mov rdi, zero
        call print
    jmp .__if_end_2
.__else_3:
    cmp rbx, 9
    jg .__else_4
        mov rdi, small
        call print
    jmp .__if_end_2
.__else_4:
        mov rdi, large
        call print
.__if_end_2:
.describe_epilogue:
    pop rbx
    ret
compare:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    cmp rbx, 0
    je .__or_body_7
    cmp rbx, 10
    jne .__else_5
.__or_body_7:
        mov rdi, edge
        call print
.__else_5:
.__if_end_6:
    cmp rbx, 0
    jle .__else_8
    cmp rbx, 10
    jge .__else_8
        mov rdi, inside
        call print
.__else_8:
.__if_end_9:
    ; Arithmetic is allowed on the left side.
    mov r11, rbx
    sub r11, rbp
    cmp r11, 3
    jge .__else_10
        mov rdi, close
        call print
.__else_10:
.__if_end_11:
    ; A single value is true if it is not zero.
    test rbp, rbp
    jz .__else_12
        mov rdi, nonzero
        call print
.__else_12:
.__if_end_13:
.compare_epilogue:
    pop rbp
    pop rbx
    ret
check_limits:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    cmp qword [rbx], 3
    jne .__or_body_16
    mov r11, [rbx]
    cmp r11, [rbx + 8]
    jl .__else_14
.__or_body_16:
        mov rdi, edge
        call print
.__else_14:
.__if_end_15:
    cmp rbp, [rbx]
    jle .__else_17
    cmp rbp, [rbx + 8]
    jge .__else_17
        mov rdi, inside
        call print
.__else_17:
.__if_end_18:
.check_limits_epilogue:
    pop rbp
    pop rbx
    ret
entry _start
_start:
    mov qword [limits.low], 3
    mov qword [limits.high], 8
    mov rdi, limits
    mov rsi, 5
    call check_limits     ; inside
    mov rdi, -5
    call describe
    mov rdi, 0
    call describe
    mov rdi, 9
    call describe
    mov rdi, 10
    call describe
    mov rdi, 10
    mov rsi, 0
    call compare      ; edge
    mov rdi, 5
    mov rsi, 4
    call compare       ; inside, close, nonzero
    mov rax, 60
    mov rdi, 0
    syscall
