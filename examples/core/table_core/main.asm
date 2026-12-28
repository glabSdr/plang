format ELF64 executable 3

struc Membox
    label .
    .length dq ?
    .size dq ?
    .data db 64 dup ?
end struc

struc DynamicSpace
    label .
    .map dq 3 dup ?
    .sizes dq 3 dup ?
    .length dq ?
    .first_free dq ?
end struc

struc TableCore
    label .
    .space_index dq ?
    .width dq ?
    .height dq ?
    .exists dq ?
end struc

segment readable writeable
; core/table_core.p: tables of bytes in dynamic memory.

; The path is searched for in the parent directories, up to the root of the project.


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




; A table of bytes in dynamic memory. It keeps only the index of its block, because
; the address of a block changes when another block is freed.


__panic_str_5 db 'Table is destroyed', 10
____panic_str_5_len = $ - __panic_str_5
db 0

__panic_str_6 db 'Out of table', 10
____panic_str_6_len = $ - __panic_str_6
db 0






; Bytes for all blocks together, and the number of blocks.
define MEMBOX_SIZE 64
define DynamicSpaceMaxNumber 3

line db '--'
__line_len = $ - line
db 0


; Fill a table with a sequence of characters.

; Print the rows from `row` on. A zero byte is shown as a dot.

dot db '.'
__dot_len = $ - dot
db 0


empty db ''
__empty_len = $ - empty
db 0

; Every pass creates a table and frees its block again. Without `destroy`, the third
; pass would not find a free block.

membox Membox
space DynamicSpace
sized_table TableCore
letters TableCore
digits TableCore
temporary TableCore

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
TableCore_destroy:
    push rbx
    mov rbx, rdi
    mov rdi, rbx
    call TableCore_exists_or_panic
    mov rdi, space
    mov rsi, [rbx]
    call DynamicSpace_free
.TableCore_destroy_epilogue:
    push rax
    mov rdi, rbx
    mov rcx, 32
    xor rax, rax
    rep stosb
    pop rax
    pop rbx
    ret
TableCore_exists_or_panic:
    push rbx
    mov rbx, rdi
    cmp qword [rbx + 24], 0
    jne .__else_1
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_5
    mov rdx, 19
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_1:
.__if_end_2:
.TableCore_exists_or_panic_epilogue:
    pop rbx
    ret
TableCore_get_row_start:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    cmp rbp, [rbx + 16]
    jl .__else_3
    mov rax, 1
    mov rdi, 2
    mov rsi, __panic_str_6
    mov rdx, 13
    syscall
    mov rax, 60
    mov rdi, 1
    syscall
.__else_3:
.__if_end_4:

    mov rdi, space
    mov rsi, [rbx]
    call DynamicSpace_get_or_panic
    mov r8, rax
    mov rax, rbp
    imul rax, [rbx + 8]
    add rax, r8
    jmp .TableCore_get_row_start_epilogue
.TableCore_get_row_start_epilogue:
    pop rbp
    pop rbx
    ret
TableCore_copy_row:
    push rbx
    push rbp
    push r12
    push r13
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r13, r10
    mov rdi, rbx
    mov rsi, r12
    call TableCore_get_row_start
    mov r8, rax
    mov rdi, rbp
    mov rsi, r12
    mov rdx, r8
    mov r10, r13
    call TableCore_write_row
.TableCore_copy_row_epilogue:
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
TableCore_write_row:
    push rbx
    push rbp
    push r12
    push r13
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r13, r10
    mov rdi, rbx
    mov rsi, rbp
    call TableCore_get_row_start
    mov r8, rax
    mov rdi, membox
    mov rsi, r8
    mov rdx, r12
    mov r10, r13
    call Membox_copy
.TableCore_write_row_epilogue:
    pop r13
    pop r12
    pop rbp
    pop rbx
    ret
TableCore_sized_copy:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov rdi, sized_table
    mov rsi, rbp
    mov rdx, r12
    call TableCore_new

    ; From here on, `rbp` and `r12` are the size of the area to copy.
    cmp rbp, [rbx + 8]
    jle .__else_5
    mov rbp, [rbx + 8]
.__else_5:
.__if_end_6:
    cmp r12, [rbx + 16]
    jle .__else_7
    mov r12, [rbx + 16]
.__else_7:
.__if_end_8:
.__loop_9:
    cmp r12, 0
    jne .__else_11
    jmp .__loop_end_10
.__else_11:
.__if_end_12:
    dec r12
    mov rdi, rbx
    mov rsi, sized_table
    mov rdx, r12
    mov r10, rbp
    call TableCore_copy_row
    jmp .__loop_9
.__loop_end_10:

        mov rax, sized_table
    jmp .TableCore_sized_copy_epilogue
.TableCore_sized_copy_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
TableCore_resize:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov rdi, rbx
    call TableCore_exists_or_panic
    mov rdi, rbx
    mov rsi, rbp
    mov rdx, r12
    call TableCore_sized_copy
    mov r8, rax
    mov r9, [rbx]
    mov rax, [r8]
    mov [rbx], rax
    mov [rbx + 8], rbp
    mov [rbx + 16], r12

    mov rdi, space
    mov rsi, r9
    call DynamicSpace_free
.TableCore_resize_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
fill:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov rdi, rbx
    mov rsi, 0
    call TableCore_get_row_start
    mov r8, rax
    ; `data` follows two fields of 8 bytes.
    add r8, membox
    add r8, 16
    mov r9, [rbx + 8]
    mov rax, [rbx + 16]
    imul r9, rax
    mov r10, 0
.__for_1:
    cmp r10, r9
    jge .__for_end_2
        mov rax, rbp
        mov [r8], al
        inc r8
        inc rbp
    inc r10
    jmp .__for_1
.__for_end_2:
.fill_epilogue:
    pop rbp
    pop rbx
    ret
show:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
.__loop_3:
        cmp rbp, [rbx + 16]
        jl .__else_5
            jmp .__loop_end_4
.__else_5:
.__if_end_6:
        mov rdi, rbx
        mov rsi, rbp
        call TableCore_get_row_start
        mov r8, rax
        add r8, membox
        add r8, 16
        mov r9, [rbx + 8]
        mov rdi, r8
        mov rsi, r9
        call show_bytes
        inc rbp
    jmp .__loop_3
.__loop_end_4:
    mov rdi, line
    call println
.show_epilogue:
    pop rbp
    pop rbx
    ret
show_bytes:
    push rbx
    push rbp
    mov rbx, rdi
    mov rbp, rsi
    mov r8, 0
.__for_7:
    cmp r8, rbp
    jge .__for_end_8
        movzx rax, byte [rbx]
        cmp rax, 0
        jne .__else_9
            mov rax, 1
            mov rdi, 1
            mov rsi, dot
            mov rdx, 1
            syscall
        jmp .__if_end_10
.__else_9:
            mov rax, 1
            mov rdi, 1
            mov rsi, rbx
            mov rdx, 1
            syscall
.__if_end_10:
        inc rbx
    inc r8
    jmp .__for_7
.__for_end_8:
    mov rdi, empty
    call println
.show_bytes_epilogue:
    pop rbp
    pop rbx
    ret
use_temporary_tables:
    push rbx
    mov rbx, rdi
.__loop_11:
    mov rdi, temporary
    mov rsi, rbx
    mov rdx, 1
    call TableCore_new
        mov rdi, temporary
        mov rsi, 'A'
        call fill
        mov rdi, temporary
        mov rsi, 0
        call show
        mov rdi, temporary
        call TableCore_destroy
        dec rbx
        cmp rbx, 0
        jne .__else_13
            jmp .__loop_end_12
.__else_13:
.__if_end_14:
    jmp .__loop_11
.__loop_end_12:
.use_temporary_tables_epilogue:
    pop rbx
    ret
entry _start
_start:
    mov rdi, membox
    call Membox_new
    mov rdi, space
    call DynamicSpace_new
    mov rdi, letters
    mov rsi, 3
    mov rdx, 2
    call TableCore_new
    mov rdi, digits
    mov rsi, 2
    mov rdx, 2
    call TableCore_new
    mov rdi, letters
    mov rsi, 'a'
    call fill
    mov rdi, digits
    mov rsi, '0'
    call fill
    mov rdi, letters
    mov rsi, 0
    call show

    ; The block of `letters` is replaced, and the block of `digits` moves in memory.
    mov rdi, letters
    mov rsi, 5
    mov rdx, 3
    call TableCore_resize
    mov rdi, letters
    mov rsi, 0
    call show
    mov rdi, digits
    mov rsi, 0
    call show

    mov rdi, letters
    mov rsi, 2
    mov rdx, 1
    call TableCore_resize
    mov rdi, letters
    mov rsi, 0
    call show

    mov rdi, 3
    call use_temporary_tables

    ; The block of `digits` moves again when `letters` is destroyed.
    mov rdi, letters
    call TableCore_destroy
    mov rdi, digits
    mov rsi, 0
    call show

    ; Rows are checked.
    mov rdi, digits
    mov rsi, 2
    call TableCore_get_row_start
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
TableCore_new:
    push rbx
    push rbp
    push r12
    mov rbx, rdi
    mov rbp, rsi
    mov r12, rdx
    mov r8, rbp
    imul r8, r12
    mov rdi, space
    mov rsi, r8
    call DynamicSpace_alloc
    mov r9, rax
    mov qword [rbx], r9
    mov qword [rbx + 8], rbp
    mov qword [rbx + 16], r12
    mov qword [rbx + 24], 1
.TableCore_new_epilogue:
    pop r12
    pop rbp
    pop rbx
    ret
