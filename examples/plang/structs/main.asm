format ELF64 executable 3

struc Rect
    label .
    .width dq ?
    .height dq ?
end struc

struc Buffer
    label .
    .used dq ?
    .data db 16 dup ?
end struc

segment readable writeable
; Structs: instances, a literal, access by name and through a pointer.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_area db 'area:'
__t_area_len = $ - t_area
db 0
t_grown db 'grown:'
__t_grown_len = $ - t_grown
db 0
t_literal db 'literal:'
__t_literal_len = $ - t_literal
db 0



rect Rect
buffer Buffer

; Print a zero-terminated string.

; Print the name of a check and whether the value is the expected one.



; Elements of a byte array are written one by one.


square Rect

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
area:
    push rbx
    mov rbx, rdi
    mov rax, [rbx]
    imul rax, [rbx + 8]
.area_epilogue:
    pop rbx
    ret
grow:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    add [rbx], rbp
    add [rbx + 8], rbp
.grow_epilogue:
    pop rbp
    pop rbx
    ret
fill:
    push rbx
    mov rbx, rdi
    mov byte [rbx + 8 + 0], 'a'
    mov byte [rbx + 8 + 1], 'b'
    mov byte [rbx + 8 + 2], 10
    mov qword [rbx], 3
.fill_epilogue:
    pop rbx
    ret
show:
    push rbx
    mov rbx, rdi
    mov r8, rbx
    add r8, 8
    mov r9, [rbx]
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, r9
    syscall
.show_epilogue:
    pop rbx
    ret
entry _start
_start:
    ; Access by name.
    mov qword [rect.width], 3
    mov qword [rect.height], 4
    mov rdi, rect
    call area
    mov rdi, t_area
    mov rsi, rax
    mov rdx, 12
    call check

    mov rdi, rect
    mov rsi, 2
    call grow
    mov rdi, rect
    call area
    mov rdi, t_grown
    mov rsi, rax
    mov rdx, 30
    call check

    mov qword [square.width], 7
    mov qword [square.height], 7
    mov rdi, square
    call area
    mov rdi, t_literal
    mov rsi, rax
    mov rdx, 49
    call check

    mov rdi, buffer
    call fill
    mov rdi, buffer
    call show
    mov rax, 60
    mov rdi, 0
    syscall
