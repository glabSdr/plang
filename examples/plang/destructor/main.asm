format ELF64 executable 3

struc Writer
    label .
    .fd dq ?
    .used dq ?
    .data db 64 dup ?
end struc

segment readable writeable
; Destructor: `destroy` holds the final logic of a struct.

; When `destroy` returns, the memory of the instance is filled with zeros. After the
; call, the name of the instance cannot be used in the same block any more.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_total db 'total:'
__t_total_len = $ - t_total
db 0
t_cleared db 'cleared:'
__t_cleared_len = $ - t_cleared
db 0
t_early db 'early return:'
__t_early_len = $ - t_early
db 0
hello db 'hello, '
__hello_len = $ - hello
db 0
world db 'world'
__world_len = $ - world
db 0
ending db '!', 10
__ending_len = $ - ending
db 0

; Collects text and writes it with one system call.




; Print the name of a check and whether the value is the expected one.

; The sum of the fields of a destroyed writer is 0.





output Writer
words Writer
empty Writer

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
sum_fields:
    push rbx
    mov rbx, rdi
    mov rax, [rbx]
    add rax, [rbx + 8]
.sum_fields_epilogue:
    pop rbx
    ret
check_cleared:
    mov rdi, output
    call sum_fields
    mov rdi, t_cleared
    mov rsi, rax
    mov rdx, 0
    call check
    ret
print_words:
    push rbx
    mov rbx, rdi
.__loop_3:
        ; The same memory is used for every pass.
    mov rdi, words
    mov rsi, 1
    call Writer_new
        mov rdi, words
        mov rsi, world
        call Writer_put
        mov rdi, words
        mov rsi, ending
        call Writer_destroy
        dec rbx
        cmp rbx, 0
        jne .__else_5
            jmp .__loop_end_4
.__else_5:
.__if_end_6:
    jmp .__loop_3
.__loop_end_4:
.print_words_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, output
    mov rsi, 1
    call Writer_new
    mov rdi, output
    mov rsi, hello
    call Writer_put
    mov rdi, output
    mov rsi, world
    call Writer_put
    mov rdi, output
    mov rsi, ending
    call Writer_destroy
    mov r8, rax
    mov rdi, t_total
    mov rsi, r8
    mov rdx, 14
    call check
    call check_cleared

    mov rdi, 2
    call print_words

    mov rdi, empty
    mov rsi, 1
    call Writer_new
    mov rdi, empty
    mov rsi, ending
    call Writer_destroy
    mov rdi, t_early
    mov rsi, rax
    mov rdx, 0
    call check
    mov rax, 60
    mov rdi, 0
    syscall
Writer_put:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    xor r8, r8
.strlen_start_120:
    cmp byte [rbp + r8], 0
    je .strlen_done_120
    inc r8
    jmp .strlen_start_120
.strlen_done_120:
    mov r9, 0
.__for_7:
    cmp r9, r8
    jge .__for_end_8
    mov r10, [rbx + 8]
    movzx rax, byte [rbp]
    mov byte [rbx + 16 + r10], al
    add qword [rbx + 8], 1
    inc rbp
    inc r9
    jmp .__for_7
.__for_end_8:
.Writer_put_epilogue:
    pop rbp
    pop rbx
    ret
Writer_destroy:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, [rbx + 8]
    cmp rax, 0
    jne .__else_9
        mov rax, 0
    jmp .Writer_destroy_epilogue
.__else_9:
.__if_end_10:
    mov rdi, rbx
    mov rsi, rbp
    call Writer_put
    mov r8, rbx
    add r8, 16
    mov r9, [rbx + 8]
    mov r10, [rbx]
    mov rax, 1
    mov rdi, r10
    mov rsi, r8
    mov rdx, r9
    syscall
    jmp .Writer_destroy_epilogue
.Writer_destroy_epilogue:
    push rax
    mov rdi, rbx
    mov rcx, 80
    xor rax, rax
    rep stosb
    pop rax
    pop rbp
    pop rbx
    ret
Writer_new:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov qword [rbx], rbp
    mov qword [rbx + 8], 0
.Writer_new_epilogue:
    pop rbp
    pop rbx
    ret
