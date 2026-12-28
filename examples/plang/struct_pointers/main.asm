format ELF64 executable 3

struc Size
    label .
    .width dq ?
    .height dq ?
end struc

segment readable writeable
; Pointers to structs: several arguments of one type, typed locals and `Self`.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_wider db 'wider:'
__t_wider_len = $ - t_wider
db 0
t_sum db 'sum:'
__t_sum_len = $ - t_sum
db 0
t_named db 'named:'
__t_named_len = $ - t_named
db 0





; Print the name of a check and whether the value is the expected one.

; Two pointers to the same struct.



small Size
large Size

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
sum:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, [rbx]
    add rax, [rbp]
    add rax, [rbx + 8]
    add rax, [rbp + 8]
.sum_epilogue:
    pop rbp
    pop rbx
    ret
entry _start
_start:
    mov rdi, small
    mov rsi, 2
    mov rdx, 10
    call Size_new
    mov rdi, large
    mov rsi, 5
    mov rdx, 20
    call Size_new
    ; With a struct as its type, a local holds a pointer.
    mov rdi, small
    mov rsi, large
    call Size_wider
    mov r8, rax
    mov rax, [r8]
    mov rdi, t_wider
    mov rsi, rax
    mov rdx, 5
    call check

    mov rdi, small
    mov rsi, 4
    mov rdx, large
    call Size_grow
    mov rdi, small
    mov rsi, large
    call sum
    mov rdi, t_sum
    mov rsi, rax
    mov rdx, 51
    call check

    ; The local `width` does not hide the field.
    mov r9, 1
    add r9, [small.width]
    mov rdi, t_named
    mov rsi, r9
    mov rdx, 7
    call check
    mov rax, 60
    mov rdi, 0
    syscall
Size_wider:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rax, [rbp]
    cmp [rbx], rax
    jle .__else_3
        mov rax, rbx
    jmp .Size_wider_epilogue
.__else_3:
.__if_end_4:
        mov rax, rbp
    jmp .Size_wider_epilogue
.Size_wider_epilogue:
    pop rbp
    pop rbx
    ret
Size_grow:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    add [rbx], rbp
    mov rax, [r12 + 8]
    mov [rbx + 8], rax
.Size_grow_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
Size_new:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov qword [rbx], rbp
    mov qword [rbx + 8], r12
.Size_new_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
