format ELF64 executable 3

segment readable writeable
; Loops: `for` with both kinds of ranges, `loop`, `break`, `continue`, nesting.

star db '*'
__star_len = $ - star
db 0
newline db 10
__newline_len = $ - newline
db 0
digits db '0123456789'
__digits_len = $ - digits
db 0

; Nested `for`. Locals survive system calls, but not calls of other functions.

; `continue` skips even numbers, `break` stops after 7.

; `loop` runs until `break`.


segment readable executable
triangle:
    push rbx
    mov rbx, rdi
    mov r8, 1
.__for_1:
    cmp r8, rbx
    jg .__for_end_2
        mov r9, 0
.__for_3:
        cmp r9, r8
        jge .__for_end_4
            mov rax, 1
            mov rdi, 1
            mov rsi, star
            mov rdx, 1
            syscall
        inc r9
        jmp .__for_3
.__for_end_4:
        mov rax, 1
        mov rdi, 1
        mov rsi, newline
        mov rdx, 1
        syscall
    inc r8
    jmp .__for_1
.__for_end_2:
.triangle_epilogue:
    pop rbx
    ret
odd_digits:
    mov r8, 0
.__for_5:
    cmp r8, 10
    jge .__for_end_6
        mov rax, r8
        and rax, 1
        cmp rax, 0
        jne .__else_7
            inc r8
            jmp .__for_5
.__else_7:
.__if_end_8:
        mov r9, r8
        add r9, digits
        mov rax, 1
        mov rdi, 1
        mov rsi, r9
        mov rdx, 1
        syscall
        cmp r8, 7
        jne .__else_9
            jmp .__for_end_6
.__else_9:
.__if_end_10:
    inc r8
    jmp .__for_5
.__for_end_6:
    mov rax, 1
    mov rdi, 1
    mov rsi, newline
    mov rdx, 1
    syscall
    ret
countdown:
    push rbx
    mov rbx, rdi
.__loop_11:
        mov r8, rbx
        add r8, digits
        mov rax, 1
        mov rdi, 1
        mov rsi, r8
        mov rdx, 1
        syscall
        cmp rbx, 0
        jne .__else_13
            jmp .__loop_end_12
.__else_13:
.__if_end_14:
        dec rbx
    jmp .__loop_11
.__loop_end_12:
    mov rax, 1
    mov rdi, 1
    mov rsi, newline
    mov rdx, 1
    syscall
.countdown_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, 4
    call triangle
    call odd_digits
    mov rdi, 5
    call countdown
    mov rax, 60
    mov rdi, 0
    syscall
