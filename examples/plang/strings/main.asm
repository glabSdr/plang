format ELF64 executable 3

segment readable writeable
; Strings: escape sequences, local strings and the length of an argument.

table db 'a', 9, 'b', 10
__table_len = $ - table
db 0
slash db 'back\slash', 10
__slash_len = $ - slash
db 0
comment db '// not a comment', 10
__comment_len = $ - comment
db 0

; Print a zero-terminated string.

inner db 'local', 10
__inner_len = $ - inner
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
entry _start
_start:
    mov rdi, table
    call print
    mov rdi, slash
    call print
    mov rdi, comment
    call print

    ; The text of a local string is stored in the data segment as well.
    mov r8, inner
    mov rdi, r8
    call print

    mov rax, 60
    mov rdi, 0
    syscall
