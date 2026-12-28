format ELF64 executable 3

segment readable writeable
; Modules: `use` merges other `.p` files into the program.

; `numbers.p` also uses `text.p`; the file is still included only once.

; Text output shared by the other files.

newline db 10
__newline_len = $ - newline
db 0
space db ' '
__space_len = $ - space
db 0

; Print a zero-terminated string.
; Output of numbers.


define SQUARES 5

digits rb 20

; Print a number that is not negative.

; Arguments keep their values across calls, so `n` is used as the counter.

title db 'squares:'
__title_len = $ - title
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
print_number:
    push rbx
    mov rbx, rdi
    mov r8, digits
    add r8, 20
.__loop_1:
        dec r8
        mov rax, rbx
        xor rdx, rdx
        mov rcx, 10
        idiv rcx
        mov rax, rdx
        add rax, '0'
        mov [r8], al
        mov rax, rbx
        xor rdx, rdx
        mov rcx, 10
        idiv rcx
        mov rbx, rax
        cmp rbx, 0
        jne .__else_3
            jmp .__loop_end_2
.__else_3:
.__if_end_4:
    jmp .__loop_1
.__loop_end_2:
    mov rax, digits
    add rax, 20
    sub rax, r8
    mov r9, rax
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, r9
    syscall
.print_number_epilogue:
    pop rbx
    ret
print_squares:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
.__loop_5:
        cmp rbx, rbp
        jle .__else_7
            jmp .__loop_end_6
.__else_7:
.__if_end_8:
        mov rdi, space
        call print
        mov rax, rbx
        imul rax, rbx
        mov rdi, rax
        call print_number
        inc rbx
    jmp .__loop_5
.__loop_end_6:
.print_squares_epilogue:
    pop rbp
    pop rbx
    ret
entry _start
_start:
    mov rdi, title
    call print
    mov rdi, 1
    mov rsi, SQUARES
    call print_squares
    mov rdi, newline
    call print
    mov rax, 60
    mov rdi, 0
    syscall
