format ELF64 executable 3

segment readable writeable
; core/print.p: text output.


new_line db 10
__new_line_len = $ - new_line
db 0


first db 'print does not end the line, '
__first_len = $ - first
db 0
second db 'println does'
__second_len = $ - second
db 0
empty db ''
__empty_len = $ - empty
db 0
names rq 2

hello db 'hello, '
__hello_len = $ - hello
db 0

world db 'world'
__world_len = $ - world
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
greet:
    push rbx
    mov rbx, rdi
    mov r8, hello
    mov rdi, r8
    call print
    mov rdi, rbx
    call println
.greet_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, first
    call print
    mov rdi, second
    call println

    ; An empty line.
    mov rdi, empty
    call println

    ; A string is passed as an address, so it can also be read from memory.
    mov r8, world
    mov [names], r8
    mov rdi, [names]
    call greet

    ; The line break of the library can be used on its own.
    mov rdi, new_line
    call print
    mov rax, 60
    mov rdi, 0
    syscall
