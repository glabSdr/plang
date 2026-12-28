format ELF64 executable 3

struc Log
    label .
    .prefix dq ?
    .prefix_len dq ?
    .entries dq ?
end struc

struc Service
    label .
    .name dq ?
    .parent dq ?
    .id dq ?
end struc

segment readable writeable
; Static instances in several files: order of initialization and dependencies.

; Instances are initialized in the order of their declarations. A file merged with
; `use` comes first, so `log` is ready when the services below are created.

; `log` and the methods of `Log` are defined in log.p and used here.

; A log with its own static instance. Other files use the instance and its methods.



newline db 10
__newline_len = $ - newline
db 0
__anon_str_0 db '[log] '
____anon_str_0_len = $ - __anon_str_0
db 0



n_disk db 'disk'
__n_disk_len = $ - n_disk
db 0
n_net db 'net'
__n_net_len = $ - n_net
db 0
started db 'main started'
__started_len = $ - started
db 0




log Log
disk Service
net Service

segment readable executable
Log_write:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov r8, [rbx]
    mov r9, [rbx + 8]
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, r9
    syscall
    xor r10, r10
.strlen_start_12:
    cmp byte [rbp + r10], 0
    je .strlen_done_12
    inc r10
    jmp .strlen_start_12
.strlen_done_12:
    mov rax, 1
    mov rdi, 1
    mov rsi, rbp
    mov rdx, r10
    syscall
    mov rax, 1
    mov rdi, 1
    mov rsi, newline
    mov rdx, 1
    syscall
    add qword [rbx + 16], 1
.Log_write_epilogue:
    pop rbp
    pop rbx
    ret
Log_count:
    push rbx
    mov rbx, rdi
        mov rax, [rbx + 16]
    jmp .Log_count_epilogue
.Log_count_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, log
    mov rsi, __anon_str_0
    call Log_new
    mov rdi, disk
    mov rsi, n_disk
    mov rdx, 0
    call Service_new
    mov rdi, net
    mov rsi, n_net
    mov rdx, disk
    call Service_new
    mov rdi, log
    mov rsi, started
    call Log_write

    ; `net` holds the address of `disk`: 10 * 2 + 1
    mov r8, [net.parent]
    mov r9, [r8 + 16]
    mov r10, [net.id]
    imul r10, 10
    add r10, r9
    mov rax, 60
    mov rdi, r10
    syscall
Log_new:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    xor r8, r8
.strlen_start_5:
    cmp byte [rbp + r8], 0
    je .strlen_done_5
    inc r8
    jmp .strlen_start_5
.strlen_done_5:
    mov qword [rbx], rbp
    mov qword [rbx + 8], r8
    mov qword [rbx + 16], 0
.Log_new_epilogue:
    pop rbp
    pop rbx
    ret
Service_new:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov rdi, log
    call Log_count
    mov r8, rax
    mov qword [rbx], rbp
    mov qword [rbx + 8], r12
    mov rcx, r8
    add rcx, 1
    mov qword [rbx + 16], rcx
    mov rdi, log
    mov rsi, rbp
    call Log_write
.Service_new_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
