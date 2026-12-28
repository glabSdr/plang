format ELF64 executable 3

struc Config
    label .
    .title dq ?
    .width dq ?
    .height dq ?
    .cells dq 4 dup ?
end struc

segment readable writeable
; Constructor: `new` describes the initial field values of a struct.



__anon_str_0 db 'config'
____anon_str_0_len = $ - __anon_str_0
db 0
config.title dq __anon_str_0
config.width dq 6
config.height dq 7
config.cells dq 4 dup(1)
newline db 10
__newline_len = $ - newline
db 0


segment readable executable
entry _start
_start:
    mov rax, 1
    mov rdi, 1
    mov rsi, [config.title]
    mov rdx, 6
    syscall
    mov rax, 1
    mov rdi, 1
    mov rsi, newline
    mov rdx, 1
    syscall

    ; 6 * 7 + the last cell
    mov r8, [config.width]
    imul r8, [config.height]
    add r8, [config.cells + 24]
    mov rax, 60
    mov rdi, r8
    syscall
