format ELF64 executable 3

struc Membox
    label .
    .length dq ?
    .size dq ?
    .data db 32 dup ?
end struc

struc DynamicSpace
    label .
    .map dq 3 dup ?
    .sizes dq 3 dup ?
    .length dq ?
    .first_free dq ?
end struc

segment readable writeable
; core/dynamic_space.p: blocks with an index that does not change.

; The file creates `membox`, the memory for all blocks. A program must have only one
; DynamicSpace, because `free` corrects the addresses only in its own table.


new_line db 10
__new_line_len = $ - new_line
db 0






__panic_str_0 db 'Out of dynamic space!', 10
____panic_str_0_len = $ - __panic_str_0
db 0



__panic_str_1 db 'Out of dynamic space!', 10
____panic_str_1_len = $ - __panic_str_1
db 0






__panic_str_2 db 'Out of dynamic space max number', 10
____panic_str_2_len = $ - __panic_str_2
db 0

__panic_str_3 db 'Tried to get free area', 10
____panic_str_3_len = $ - __panic_str_3
db 0

__panic_str_4 db 'Tried to get free area', 10
____panic_str_4_len = $ - __panic_str_4
db 0



define MEMBOX_SIZE 32
define DynamicSpaceMaxNumber 3


red db 'red'
__red_len = $ - red
db 0
green db 'green'
__green_len = $ - green
db 0
blue db 'blue'
__blue_len = $ - blue
db 0
yellow db 'yellow'
__yellow_len = $ - yellow
db 0
digits db '0123456789'
__digits_len = $ - digits
db 0
colon db ': '
__colon_len = $ - colon
db 0
at_text db ' at '
__at_text_len = $ - at_text
db 0

; Store a text in a new block and return the index of the block.



; Print the index, the content and the address of a block.

membox Membox
blocks DynamicSpace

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
finish:
    mov rax, 60
    mov rdi, 0
    syscall
    ret
panic:
    push rbx
    mov rbx, rdi
    mov rdi, rbx
    call println
    mov rax, 60
    mov rdi, 1
    syscall
.panic_epilogue:
    pop rbx
    ret
Membox_is_it_possible_to_alloc_or_panic:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov r11, [rbx]
    add r11, rbp
    cmp r11, [rbx + 8]
    jle .__else_1
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_0
    mov rdx, 22
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_1:
.__if_end_2:

    jmp .Membox_is_it_possible_to_alloc_or_panic_epilogue
.Membox_is_it_possible_to_alloc_or_panic_epilogue:
    pop rbp
    pop rbx
    ret
Membox_alloc:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbx
    mov rsi, rbp
    call Membox_is_it_possible_to_alloc_or_panic
    mov rax, [rbx]
    add [rbx], rbp

    jmp .Membox_alloc_epilogue
.Membox_alloc_epilogue:
    pop rbp
    pop rbx
    ret
Membox_copy:
    push rbx
    push rbp
    push r12
    push r13
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r13, r10
.__loop_3:
    cmp r13, 0
    jne .__else_5
    jmp .__loop_end_4
.__else_5:
.__if_end_6:
    movzx rax, byte [rbx + 16 + r12]
    mov byte [rbx + 16 + rbp], al
    inc rbp
    inc r12
    dec r13
    jmp .__loop_3
.__loop_end_4:
.Membox_copy_epilogue:
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
Membox_is_it_possible_to_free_or_panic:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r11, rbp
    add r11, r12
    cmp r11, [rbx]
    jle .__else_7
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_1
    mov rdx, 22
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_7:
.__if_end_8:

    jmp .Membox_is_it_possible_to_free_or_panic_epilogue
.Membox_is_it_possible_to_free_or_panic_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
Membox_free:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov rdi, rbx
    mov rsi, rbp
    mov rdx, r12
    call Membox_is_it_possible_to_free_or_panic

    ; Move the [rbx + 16] after the block to its place.
    mov r8, rbp
    mov r9, rbp
    add r9, r12
.__loop_9:
    cmp r9, [rbx]
    jl .__else_11
    jmp .__loop_end_10
.__else_11:
.__if_end_12:
    movzx rax, byte [rbx + 16 + r9]
    mov byte [rbx + 16 + r8], al
    inc r8
    inc r9
    jmp .__loop_9
.__loop_end_10:

    ; Clear the space that became free at the end.
.__loop_13:
    cmp r8, [rbx]
    jl .__else_15
    jmp .__loop_end_14
.__else_15:
.__if_end_16:
    mov byte [rbx + 16 + r8], 0
    inc r8
    jmp .__loop_13
.__loop_end_14:

    sub [rbx], r12
    jmp .Membox_free_epilogue
.Membox_free_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
DynamicSpace_alloc:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbx
    mov rsi, [rbx + 56]
    call DynamicSpace_is_it_possible_to_get
    mov rdi, membox
    mov rsi, rbp
    call Membox_alloc
    mov r8, rax
    mov r9, [rbx + 56]
    mov [rbx + r9*8], r8
    mov [rbx + 24 + r9*8], rbp

    ; Find the next free r9.
    mov r10, r9
    add r10, 1
.__loop_1:
    cmp r10, DynamicSpaceMaxNumber
    jl .__else_3
    jmp .__loop_end_2
.__else_3:
.__if_end_4:
    cmp qword [rbx + r10*8], -1
    jne .__else_5
    jmp .__loop_end_2
.__else_5:
.__if_end_6:
    inc r10
    jmp .__loop_1
.__loop_end_2:
    mov [rbx + 56], r10

        mov rax, r9
    jmp .DynamicSpace_alloc_epilogue
.DynamicSpace_alloc_epilogue:
    pop rbp
    pop rbx
    ret
DynamicSpace_is_it_possible_to_get:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    cmp rbp, DynamicSpaceMaxNumber
    jl .__else_7
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_2
    mov rdx, 32
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_7:
.__if_end_8:

    jmp .DynamicSpace_is_it_possible_to_get_epilogue
.DynamicSpace_is_it_possible_to_get_epilogue:
    pop rbp
    pop rbx
    ret
DynamicSpace_get_or_panic:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbx
    mov rsi, rbp
    call DynamicSpace_is_it_possible_to_get
    mov rax, [rbx + rbp*8]
    cmp rax, -1
    jne .__else_9
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_3
    mov rdx, 23
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_9:
.__if_end_10:
    mov rdx, [rbx + 24 + rbp*8]

    jmp .DynamicSpace_get_or_panic_epilogue
.DynamicSpace_get_or_panic_epilogue:
    pop rbp
    pop rbx
    ret
DynamicSpace_remove_or_panic:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbx
    mov rsi, rbp
    call DynamicSpace_is_it_possible_to_get
    mov rax, [rbx + rbp*8]
    cmp rax, -1
    jne .__else_11
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_4
    mov rdx, 23
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_11:
.__if_end_12:
    mov qword [rbx + rbp*8], -1

    mov rdx, [rbx + 24 + rbp*8]
    mov qword [rbx + 24 + rbp*8], 0

    cmp rbp, [rbx + 56]
    jge .__else_13
    mov [rbx + 56], rbp
.__else_13:
.__if_end_14:

    jmp .DynamicSpace_remove_or_panic_epilogue
.DynamicSpace_remove_or_panic_epilogue:
    pop rbp
    pop rbx
    ret
DynamicSpace_free:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbx
    mov rsi, rbp
    call DynamicSpace_remove_or_panic
    mov r8, rax
    mov r9, rdx

    ; Blocks with higher addresses move down by `r9`. Their indexes may be lower,
    ; because indexes are used again. A free index holds -1 and is skipped.
    mov r10, 0
.__for_15:
    cmp r10, DynamicSpaceMaxNumber
    jge .__for_end_16
    cmp [rbx + r10*8], r8
    jle .__else_17
    sub [rbx + r10*8], r9
.__else_17:
.__if_end_18:
    inc r10
    jmp .__for_15
.__for_end_16:

    ; Last, because locals are not kept across calls.
    mov rdi, membox
    mov rsi, r8
    mov rdx, r9
    call Membox_free
.DynamicSpace_free_epilogue:
    pop rbp
    pop rbx
    ret
save:
    push rbx
    mov rbx, rdi
    xor r8, r8
.strlen_start_356:
    cmp byte [rbx + r8], 0
    je .strlen_done_356
    inc r8
    jmp .strlen_start_356
.strlen_done_356:
    mov rdi, blocks
    mov rsi, r8
    call DynamicSpace_alloc
    mov rdi, rax
    mov rsi, rbx
    call write_text
.save_epilogue:
    pop rbx
    ret
write_text:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, blocks
    mov rsi, rbx
    call DynamicSpace_get_or_panic
    mov r8, rax
    mov r9, rdx
    mov r10, 0
.__for_1:
    cmp r10, r9
    jge .__for_end_2
        movzx rax, byte [rbp]
        mov [membox.data + r8], al
        inc r8
        inc rbp
    inc r10
    jmp .__for_1
.__for_end_2:
        mov rax, rbx
    jmp .write_text_epilogue
.write_text_epilogue:
    pop rbp
    pop rbx
    ret
print_digit:
    push rbx
    mov rbx, rdi
    mov r8, digits
    add r8, rbx
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, 1
    syscall
.print_digit_epilogue:
    pop rbx
    ret
show:
    push rbx
    mov rbx, rdi
    mov rdi, rbx
    call print_digit
    mov rdi, colon
    call print

    ; The address is asked for every time and never kept.
    mov rdi, blocks
    mov rsi, rbx
    call DynamicSpace_get_or_panic
    mov r8, membox
    add r8, 16
    add r8, rax
    mov r9, rdx
    mov rax, 1
    mov rdi, 1
    mov rsi, r8
    mov rdx, r9
    syscall

    mov rdi, at_text
    call print
    mov rdi, blocks
    mov rsi, rbx
    call DynamicSpace_get_or_panic
    mov rdi, rax
    call print_digit
    mov rdi, new_line
    call print
.show_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, membox
    call Membox_new
    mov rdi, blocks
    call DynamicSpace_new
    mov rdi, red
    call save
    mov rdi, green
    call save
    mov rdi, blue
    call save
    mov rdi, 0
    call show
    mov rdi, 1
    call show
    mov rdi, 2
    call show
    mov rdi, new_line
    call print

    ; `green` and `blue` move, but keep their indexes.
    mov rdi, blocks
    mov rsi, 0
    call DynamicSpace_free
    mov rdi, 1
    call show
    mov rdi, 2
    call show
    mov rdi, new_line
    call print

    ; The free index 0 is used again. The block lies behind all others.
    mov rdi, yellow
    call save
    mov rdi, rax
    call show

    ; All 3 indexes are in use.
    mov rdi, red
    call save
    call finish
Membox_new:
    push rbx
    mov rbx, rdi
    mov qword [rbx], 0
    mov rcx, MEMBOX_SIZE
    mov qword [rbx + 8], rcx
    mov rax, 0
    lea rdi, [rbx + 16]
    mov rcx, MEMBOX_SIZE
    rep stosb
.Membox_new_epilogue:
    pop rbx
    ret
DynamicSpace_new:
    push rbx
    mov rbx, rdi
    mov qword [rbx + 56], 0
    mov rax, -1
    lea rdi, [rbx]
    mov rcx, DynamicSpaceMaxNumber
    rep stosq
    mov rax, 0
    lea rdi, [rbx + 24]
    mov rcx, DynamicSpaceMaxNumber
    rep stosq
.DynamicSpace_new_epilogue:
    pop rbx
    ret
