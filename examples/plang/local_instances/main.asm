format ELF64 executable 3

struc Line
    label .
    .length dq ?
    .stars db 16 dup ?
end struc

struc Tally
    label .
    .lines dq ?
end struc

segment readable writeable
; Local instances: `Name.new(args)` inside functions.

; The constructor runs every time the declaration is reached. The memory is static:
; an instance exists once and is filled again by the next run.

; A line of stars.

define LINE_MAX 16






numbers db '0123456789'
__numbers_len = $ - numbers
db 0
colon db ': '
__colon_len = $ - colon
db 0



tally Tally

; A new `row` for every number from `n` to `last`. The arguments of the function keep
; their values across the calls, locals do not.

title db '6 stars: '
__title_len = $ - title
db 0


row Line
first Line

segment readable executable
Line_finish:
    push rbx
    mov rbx, rdi
    mov r8, [rbx]
    mov byte [rbx + 8 + r8], 10
.Line_finish_epilogue:
    pop rbx
    ret
Line_extend:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov r8, [rbx]
    mov byte [rbx + 8 + r8], '*'
    add [rbx], rbp
    mov rdi, rbx
    call Line_finish
.Line_extend_epilogue:
    pop rbp
    pop rbx
    ret
Line_show:
    push rbx
    mov rbx, rdi
    mov r8, rbx
    add r8, 8
    mov r9, [rbx]
    inc r9
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, r9
    syscall
.Line_show_epilogue:
    pop rbx
    ret
print_rows:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
.__loop_1:
        mov r8, rbx
        add r8, numbers
        mov rax, 1
        mov rdi, 1
        mov rsi, r8
        mov rdx, 1
        syscall
        mov rax, 1
        mov rdi, 1
        mov rsi, colon
        mov rdx, 2
        syscall
    mov rdi, row
    mov rsi, rbx
    call Line_new
        mov rdi, tally
        mov rsi, row
        call Tally_print
        cmp rbx, rbp
        jne .__else_3
            jmp .__loop_end_2
.__else_3:
.__if_end_4:
        inc rbx
    jmp .__loop_1
.__loop_end_2:
.print_rows_epilogue:
    pop rbp
    pop rbx
    ret
entry _start
_start:
    mov r8, title
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, 9
    syscall
    mov r9, 2
    mov rdi, first
    mov rsi, r9
    call Line_new
    mov rdi, first
    mov rsi, 4
    call Line_extend
    mov rdi, first
    call Line_show

    mov rdi, 1
    mov rsi, 3
    call print_rows
    mov rdi, tally
    call Tally_total
    mov r10, rax
    mov rax, 60
    mov rdi, r10
    syscall
Tally_print:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbp
    call Line_show
    add qword [rbx], 1
.Tally_print_epilogue:
    pop rbp
    pop rbx
    ret
Tally_total:
    push rbx
    mov rbx, rdi
        mov rax, [rbx]
    jmp .Tally_total_epilogue
.Tally_total_epilogue:
    pop rbx
    ret
Line_new:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov qword [rbx], rbp
    mov rax, '*'
    lea rdi, [rbx + 8]
    mov rcx, LINE_MAX
    rep stosb
    mov rdi, rbx
    call Line_finish
.Line_new_epilogue:
    pop rbp
    pop rbx
    ret
