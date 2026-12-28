format ELF64 executable 3

segment readable writeable
; FizzBuzz: functions, loops, conditions and number output together.

fizz db 'Fizz'
__fizz_len = $ - fizz
db 0
buzz db 'Buzz'
__buzz_len = $ - buzz
db 0
newline db 10
__newline_len = $ - newline
db 0
digits rb 20

; Print a number that is not negative.


; The counter is an argument, because `for` counters do not survive calls.


segment readable executable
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
print_line:
    push rbx
    mov rbx, rdi
    mov rax, rbx
    xor rdx, rdx
    mov rcx, 3
    idiv rcx
    mov r8, rdx
    mov rax, rbx
    xor rdx, rdx
    mov rcx, 5
    idiv rcx
    mov r9, rdx
    cmp r8, 0
    jne .__else_5
        mov rax, 1
        mov rdi, 1
        mov rsi, fizz
        mov rdx, 4
        syscall
.__else_5:
.__if_end_6:
    cmp r9, 0
    jne .__else_7
        mov rax, 1
        mov rdi, 1
        mov rsi, buzz
        mov rdx, 4
        syscall
.__else_7:
.__if_end_8:
    cmp r8, 0
    je .__else_9
    cmp r9, 0
    je .__else_9
        mov rdi, rbx
        call print_number
.__else_9:
.__if_end_10:
    mov rax, 1
    mov rdi, 1
    mov rsi, newline
    mov rdx, 1
    syscall
.print_line_epilogue:
    pop rbx
    ret
run:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
.__loop_11:
        mov rdi, rbx
        call print_line
        cmp rbx, rbp
        jne .__else_13
            jmp .__loop_end_12
.__else_13:
.__if_end_14:
        inc rbx
    jmp .__loop_11
.__loop_end_12:
.run_epilogue:
    pop rbp
    pop rbx
    ret
entry _start
_start:
    mov rdi, 1
    mov rsi, 15
    call run
    mov rax, 60
    mov rdi, 0
    syscall
