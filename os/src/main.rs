#![no_std]
#![no_main]
#![feature(alloc_error_handler)]

extern crate alloc;
#[macro_use]
extern crate bitflags;

use core::arch::global_asm;

#[macro_use]
mod console;
mod config;
mod lang_items;
mod loader;
mod mm;
mod sbi;
mod syscall;
mod task;
mod timer;
mod trap;

global_asm!(include_str!("entry.asm"));
global_asm!(include_str!("link_app.S"));

fn clear_bss() {
    unsafe extern "C" {
        fn sbss();
        fn ebss();
    }

    let sbss_ptr = sbss as *const () as usize;
    let ebss_ptr = ebss as *const () as usize;

    (sbss_ptr..ebss_ptr).for_each(|a| unsafe {
        (a as *mut u8).write_volatile(0)
    });
}

#[unsafe(no_mangle)]
pub fn rust_main() -> ! {
    clear_bss();

    // 初始化内核堆
    mm::init();

    println!("[kernel] Hello, world!");

    trap::init();

    loader::load_apps();

    // 开启时钟中断
    trap::enable_timer_interrupt();

    // 设置第一次时钟中断
    timer::set_next_trigger();

    task::run_first_task();

    panic!("Unreachable in rust_main!");
}
