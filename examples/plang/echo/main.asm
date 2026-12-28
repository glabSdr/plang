format ELF64 executable 3

segment readable writeable
; Input: copy standard input to standard output, one buffer at a time.

buffer rb 8


segment readable executable
entry _start
_start:
.__loop_1:
        mov rax, 0
        mov rdi, 0
        mov rsi, buffer
        mov rdx, 8
        syscall
        ; Zero means the end of the input, a negative value is an error.
        cmp rax, 0
        jg .__else_3
            jmp .__loop_end_2
.__else_3:
.__if_end_4:
        mov r8, rax
        mov rax, 1
        mov rdi, 1
        mov rsi, buffer
        mov rdx, r8
        syscall
    jmp .__loop_1
.__loop_end_2:
    mov rax, 60
    mov rdi, 0
    syscall
