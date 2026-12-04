
.altmacro
.macro SAVE_SN n
    sd s\n, (\n+1)*8(sp)
.endm
.macro LOAD_SN n
    ld s\n, (\n+1)*8(sp)
.endm

    .section .text
    .globl __switch
__switch:
    # 保存当前任务的上下文
    addi sp, sp, -13*8
    sd sp, 0(a0)

    sd ra, 0(sp)

    .set n, 0
    .rept 12
        SAVE_SN %n
        .set n, n + 1
    .endr

    # 恢复下一个任务的上下文
    ld sp, 0(a1)

    ld ra, 0(sp)

    .set n, 0
    .rept 12
        LOAD_SN %n
        .set n, n + 1
    .endr

    addi sp, sp, 13*8
    ret

