use core::arch::{asm, global_asm};

global_asm!(include_str!("trap.S"));

mod context;

use riscv::register::{
    scause::{self, Exception, Interrupt, Trap},
    sie, stval,
    stvec::{self, TrapMode},
};

use crate::config::{TRAMPOLINE, TRAP_CONTEXT};

use crate::syscall::syscall;

use crate::task::{
    current_trap_cx, current_user_token, exit_current_and_run_next, suspend_current_and_run_next,
};

use crate::timer::set_next_trigger;

pub use context::TrapContext;

pub fn init() {
    set_kernel_trap_entry();
}

fn set_kernel_trap_entry() {
    unsafe {
        stvec::write(trap_from_kernel as *const () as usize, TrapMode::Direct);
    }
}

fn set_user_trap_entry() {
    unsafe {
        stvec::write(TRAMPOLINE, TrapMode::Direct);
    }
}

// 开启时钟中断
pub fn enable_timer_interrupt() {
    unsafe {
        sie::set_stimer();
    }
}

#[unsafe(no_mangle)]
pub fn trap_handler() -> ! {
    set_kernel_trap_entry();

    let scause = scause::read();
    let stval = stval::read();

    match scause.cause() {
        // 用户程序发起系统调用
        Trap::Exception(Exception::UserEnvCall) => {
            // 先获取系统调用参数，并推进 sepc
            let (syscall_id, args) = {
                let cx = current_trap_cx();

                cx.sepc += 4;

                (cx.x[17], [cx.x[10], cx.x[11], cx.x[12]])
            };

            // 执行系统调用
            let result = syscall(syscall_id, args);

            // 重新获取 TrapContext
            // 因为 sys_exec 可能已经替换了当前进程的地址空间
            let cx = current_trap_cx();

            // 将返回值写入 a0 寄存器
            cx.x[10] = result as usize;
        }

        // 用户程序发生非法内存访问
        Trap::Exception(Exception::StoreFault) | Trap::Exception(Exception::StorePageFault) => {
            println!(
                "[kernel] PageFault in application, bad addr = {:#x}, bad instruction = {:#x}, core dumped.",
                stval,
                current_trap_cx().sepc
            );

            exit_current_and_run_next(-2);
            
        }

        // 用户程序执行非法指令
        Trap::Exception(Exception::IllegalInstruction) => {
            println!("[kernel] IllegalInstruction in application, core dumped.");

            exit_current_and_run_next(-3);
        }

        // 时钟中断，实现时间片调度
        Trap::Interrupt(Interrupt::SupervisorTimer) => {
            set_next_trigger();

            suspend_current_and_run_next();
        }

        _ => {
            panic!(
                "Unsupported trap {:?}, stval = {:#x}!",
                scause.cause(),
                stval
            );
        }
    }

    trap_return();
}

#[unsafe(no_mangle)]
pub fn trap_return() -> ! {
    set_user_trap_entry();

    let trap_cx_ptr = TRAP_CONTEXT;

    let user_satp = current_user_token();

    unsafe extern "C" {
        fn __alltraps();
        fn __restore();
    }

    let restore_va =
        __restore as *const () as usize - __alltraps as *const () as usize + TRAMPOLINE;

    unsafe {
        asm!(
            "fence.i",
            "jr {restore_va}",

            restore_va = in(reg) restore_va,

            in("a0") trap_cx_ptr,
            in("a1") user_satp,

            options(noreturn)
        );
    }
}

#[unsafe(no_mangle)]
pub fn trap_from_kernel() -> ! {
    panic!("a trap from kernel!");
}
