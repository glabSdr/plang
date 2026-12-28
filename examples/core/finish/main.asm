format ELF64 executable 3

segment readable writeable
; core/finish.p: the end of the program.

; Reads up to 16 bytes. Without input, or if the input begins with `!`, it fails.


new_line db 10
__new_line_len = $ - new_line
db 0




no_input db 'no input'
__no_input_len = $ - no_input
db 0
accepted db 'accepted'
__accepted_len = $ - accepted
db 0
input rb 16

__panic_str_0 db 'forbidden input', 10
____panic_str_0_len = $ - __panic_str_0
db 0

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
entry _start
_start:
    mov rax, 0
    mov rdi, 0
    mov rsi, input
    mov rdx, 16
    syscall
    cmp rax, 0
    jg .__else_1
        ; A string by name: the function of the library, writes to stdout.
        mov rdi, no_input
        call panic
.__else_1:
.__if_end_2:

    movzx rax, byte [input]
    cmp rax, '!'
    jne .__else_3
        ; Text in quotes: the statement of the language, writes to stderr.
        mov rax, 1
        mov rdi, 2
        mov rsi, __panic_str_0
        mov rdx, 16
        syscall
        mov rax, 60
        mov rdi, 1
        syscall
.__else_3:
.__if_end_4:

    mov rdi, accepted
    call println
    ; Exit code 0.
    call finish
