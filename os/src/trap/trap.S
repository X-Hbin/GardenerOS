.altmacro

.macro SAVE_GP n
    sd x\n, \n*8(sp)
.endm

.macro LOAD_GP n
    ld x\n, \n*8(sp)
.endm

    .section .text.trampoline
    .globl __alltraps
    .globl __restore
    .align 2

__alltraps:
    csrrw sp, sscratch, sp

    # 此时 sp 指向用户地址空间中的 TrapContext

    sd x1, 1*8(sp)
    sd x3, 3*8(sp)

    .set n, 5
    .rept 27
        SAVE_GP %n
        .set n, n+1
    .endr

    # 保存 sstatus 和 sepc
    csrr t0, sstatus
    csrr t1, sepc

    sd t0, 32*8(sp)
    sd t1, 33*8(sp)

    # 保存用户栈指针
    csrr t2, sscratch
    sd t2, 2*8(sp)

    # 获取内核页表标识
    ld t0, 34*8(sp)

    # 获取 trap_handler
    ld t1, 36*8(sp)

    # 切换内核栈
    ld sp, 35*8(sp)

    # 切换到内核地址空间
    csrw satp, t0
    sfence.vma

    # 进入 Rust Trap 处理函数
    jr t1


__restore:
    # a0: TrapContext 地址
    # a1: 用户地址空间 SATP

    # 切换到用户地址空间
    csrw satp, a1
    sfence.vma

    csrw sscratch, a0
    mv sp, a0

    # 恢复 sstatus 和 sepc
    ld t0, 32*8(sp)
    ld t1, 33*8(sp)

    csrw sstatus, t0
    csrw sepc, t1

    # 恢复通用寄存器
    ld x1, 1*8(sp)
    ld x3, 3*8(sp)

    .set n, 5
    .rept 27
        LOAD_GP %n
        .set n, n+1
    .endr

    # 恢复用户栈
    ld sp, 2*8(sp)

    sret