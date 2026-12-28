format ELF64 executable 3

segment readable writeable
; `panic`: print a message to stderr and exit with code 1.

before db 'before', 10
__before_len = $ - before
db 0
after db 'after', 10
__after_len = $ - after
db 0

__panic_str_0 db 'number must be positive', 10
____panic_str_0_len = $ - __panic_str_0
db 0


segment readable executable
require_positive:
    push rbx
    mov rbx, rdi
    cmp rbx, 0
    jg .__else_1
        mov rax, 1
        mov rdi, 2
        mov rsi, __panic_str_0
        mov rdx, 24
        syscall
        mov rax, 60
        mov rdi, 1
        syscall
.__else_1:
.__if_end_2:
.require_positive_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, 5
    call require_positive
    mov rax, 1
    mov rdi, 1
    mov rsi, before
    mov rdx, __before_len
    syscall
    mov rdi, 0
    call require_positive
    mov rax, 1
    mov rdi, 1
    mov rsi, after
    mov rdx, __after_len
    syscall
    mov rax, 60
    mov rdi, 0
    syscall
