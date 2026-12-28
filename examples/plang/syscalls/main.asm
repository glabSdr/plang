format ELF64 executable 3

segment readable writeable
; System calls: results, a pipe and a call that has no `os.` name.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_pipe db 'pipe:'
__t_pipe_len = $ - t_pipe
db 0
t_written db 'written:'
__t_written_len = $ - t_written
db 0
t_received db 'received:'
__t_received_len = $ - t_received
db 0
t_uname db 'uname:'
__t_uname_len = $ - t_uname
db 0

message db 'through a pipe', 10
__message_len = $ - message
db 0
newline db 10
__newline_len = $ - newline
db 0
ends rd 2
received rb 32
system rb 390

; Print a zero-terminated string.

; Print the name of a check and whether the value is the expected one.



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
check:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov rdi, rbx
    call print
    cmp rbp, r12
    jne .__else_1
        mov rdi, ok
        call print
    jmp .__if_end_2
.__else_1:
        mov rdi, wrong
        call print
.__if_end_2:
.check_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
transfer:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, 1
    mov rdi, rbp
    mov rsi, message
    mov rdx, __message_len
    syscall
    mov rdi, t_written
    mov rsi, rax
    mov rdx, 15
    call check
    mov rax, 3
    mov rdi, rbp
    syscall

    mov rax, 0
    mov rdi, rbx
    mov rsi, received
    mov rdx, 32
    syscall
    mov rdi, t_received
    mov rsi, rax
    mov rdx, 15
    call check
    mov rax, 3
    mov rdi, rbx
    syscall

    mov rax, 1
    mov rdi, 1
    mov rsi, received
    mov rdx, 15
    syscall
.transfer_epilogue:
    pop rbp
    pop rbx
    ret
entry _start
_start:
    mov rax, 22
    mov rdi, ends
    syscall
    mov rdi, t_pipe
    mov rsi, rax
    mov rdx, 0
    call check

    ; The descriptors are 4 bytes wide, so they are loaded explicitly.
    mov edi, [ends]
    mov esi, [ends + 4]
    call transfer

    ; uname has number 63.
    mov rax, 63
    mov rdi, system
    syscall
    mov rdi, t_uname
    mov rsi, rax
    mov rdx, 0
    call check
    mov rax, 1
    mov rdi, 1
    mov rsi, system
    mov rdx, 5
    syscall
    mov rax, 1
    mov rdi, 1
    mov rsi, newline
    mov rdx, 1
    syscall

    mov rax, 60
    mov rdi, 0
    syscall
