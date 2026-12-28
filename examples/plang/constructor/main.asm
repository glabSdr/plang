format ELF64 executable 3

struc Config
    label .
    .title dq ?
    .title_len dq ?
    .kind db ?
    .level dw ?
    .width dq ?
    .height dq ?
    .area dq ?
    .cells dq 4 dup ?
    .unused dq ?
end struc

segment readable writeable
; Constructor: static instances created with `Name.new(args)`.

; The memory of an instance is reserved in the data segment. `new` runs before the
; first statement of `main` and gets the address of the instance as `self`.

ok db ' ok', 10
__ok_len = $ - ok
db 0
wrong db ' WRONG', 10
__wrong_len = $ - wrong
db 0
t_area db 'area:'
__t_area_len = $ - t_area
db 0
t_narrow db 'narrow fields:'
__t_narrow_len = $ - t_narrow
db 0
t_cells db 'cells:'
__t_cells_len = $ - t_cells
db 0
t_untouched db 'not listed:'
__t_untouched_len = $ - t_untouched
db 0
t_method db 'method:'
__t_method_len = $ - t_method
db 0



__anon_str_0 db 'first, 6 x 7', 10
____anon_str_0_len = $ - __anon_str_0
db 0
__anon_str_1 db 'second, 2 x 3', 10
____anon_str_1_len = $ - __anon_str_1
db 0


; Print the name of a check and whether the value is the expected one.



first Config
second Config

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
entry _start
_start:
    mov rdi, first
    mov rsi, __anon_str_0
    mov rdx, 6
    mov r10, 0
    call Config_new
    mov rdi, second
    mov rsi, __anon_str_1
    mov rdx, 2
    mov r10, 3
    call Config_new
    mov rdi, first
    call Config_print_title
    mov rdi, second
    call Config_print_title

    mov rdi, t_area
    mov rsi, [first.area]
    mov rdx, 42
    call check
    movzx rax, byte [first.kind]
    movzx rdx, word [first.level]
    add rax, rdx
    mov rdi, t_narrow
    mov rsi, rax
    mov rdx, 106
    call check
    mov rdi, t_cells
    mov rsi, [second.cells + 24]
    mov rdx, 3
    call check
    mov rdi, t_untouched
    mov rsi, [second.unused]
    mov rdx, 0
    call check

    mov rdi, second
    mov rsi, 10
    call Config_resize
    mov r8, rax
    mov rdi, t_method
    mov rsi, r8
    mov rdx, 30
    call check
    mov rax, 60
    mov rdi, 0
    syscall
Config_print_title:
    push rbx
    mov rbx, rdi
    mov r8, [rbx]
    mov r9, [rbx + 8]
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, r9
    syscall
.Config_print_title_epilogue:
    pop rbx
    ret
Config_resize:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov [rbx + 19], rbp
    mov rax, rbp
    imul rax, [rbx + 27]
    mov [rbx + 35], rax
        mov rax, [rbx + 35]
    jmp .Config_resize_epilogue
.Config_resize_epilogue:
    pop rbp
    pop rbx
    ret
Config_new:
    push rbx
    push rbp
    push r12
    push r13
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r13, r10
    ; Any statements may stand before the literal.
    xor r8, r8
.strlen_start_88:
    cmp byte [rbp + r8], 0
    je .strlen_done_88
    inc r8
    jmp .strlen_start_88
.strlen_done_88:
    cmp r13, 0
    jne .__else_3
    add r13, 7
.__else_3:
.__if_end_4:
    mov qword [rbx], rbp
    mov qword [rbx + 8], r8
    mov rcx, 'c'
    mov byte [rbx + 16], cl
    mov rcx, r12
    add rcx, 1
    mov word [rbx + 17], cx
    mov qword [rbx + 19], r12
    mov qword [rbx + 27], r13
    mov rcx, r12
    imul rcx, r13
    mov qword [rbx + 35], rcx
    mov rax, r13
    lea rdi, [rbx + 43]
    mov rcx, 4
    rep stosq
.Config_new_epilogue:
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
