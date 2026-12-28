format ELF64 executable 3

struc Counter
    label .
    .value dq ?
    .step dq ?
end struc

segment readable writeable
; Methods: `impl`, access to fields through `self`, calls between methods.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_ticks db 'ticks:'
__t_ticks_len = $ - t_ticks
db 0
t_added db 'added:'
__t_added_len = $ - t_added
db 0
t_argument db 'argument:'
__t_argument_len = $ - t_argument
db 0
t_value db 'value:'
__t_value_len = $ - t_value
db 0



counter Counter

; Methods can also be called on an argument of type `&Counter`.

; Print a zero-terminated string.

; Print the name of a check and whether the value is the expected one.







segment readable executable
raise_by_two:
    push rbx
    mov rbx, rdi
    mov rdi, rbx
    mov rsi, 2
    call Counter_raise
.raise_by_two_epilogue:
    pop rbx
    ret
print:
    push rbx
    mov rbx, rdi
    xor r8, r8
.strlen_start_12:
    cmp byte [rbx + r8], 0
    je .strlen_done_12
    inc r8
    jmp .strlen_start_12
.strlen_done_12:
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
entry _start
_start:
    mov rdi, counter
    mov rsi, 10
    mov rdx, 5
    call Counter_setup
    mov rdi, counter
    call Counter_tick
    mov rdi, counter
    call Counter_tick_twice
    mov rdi, counter
    call Counter_get
    mov rdi, t_ticks
    mov rsi, rax
    mov rdx, 25
    call check

    ; The result of a method can be stored directly.
    mov rdi, counter
    mov rsi, 100
    call Counter_raise
    mov r8, rax
    mov rdi, t_added
    mov rsi, r8
    mov rdx, 125
    call check

    mov rdi, counter
    call raise_by_two
    mov rdi, t_argument
    mov rsi, rax
    mov rdx, 127
    call check

    mov rax, [counter.value]
    mov rdi, t_value
    mov rsi, rax
    mov rdx, 127
    call check
    mov rax, 60
    mov rdi, 0
    syscall
Counter_setup:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov [rbx], rbp
    mov [rbx + 8], r12
.Counter_setup_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
Counter_tick:
    push rbx
    mov rbx, rdi
    mov rax, [rbx + 8]
    add [rbx], rax
.Counter_tick_epilogue:
    pop rbx
    ret
Counter_tick_twice:
    push rbx
    mov rbx, rdi
    mov rdi, rbx
    call Counter_tick
    mov rdi, rbx
    call Counter_tick
.Counter_tick_twice_epilogue:
    pop rbx
    ret
Counter_raise:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    add [rbx], rbp
        mov rax, [rbx]
    jmp .Counter_raise_epilogue
.Counter_raise_epilogue:
    pop rbp
    pop rbx
    ret
Counter_get:
    push rbx
    mov rbx, rdi
        mov rax, [rbx]
    jmp .Counter_get_epilogue
.Counter_get_epilogue:
    pop rbx
    ret
