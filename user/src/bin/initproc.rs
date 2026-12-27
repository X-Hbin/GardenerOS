
#![no_std]
#![no_main]

#[macro_use]
extern crate user_lib;

use user_lib::{
    fork,
    wait,
    exec,
    yield_,
    exit,
};

#[unsafe(no_mangle)]
pub fn main() -> i32 {
    if fork() == 0 {
        // 子进程：启动用户 Shell
        if exec("user_shell\0") == -1 {
            println!("[initproc] Failed to execute user_shell!");
            exit(-1);
        }

        unreachable!();
    } else {
        // 父进程：持续等待并回收子进程
        loop {
            let mut exit_code: i32 = 0;
            let pid = wait(&mut exit_code);

            if pid == -1 {
                yield_();
                continue;
            }

            println!(
                "[initproc] Released a zombie process, pid={}, exit_code={}",
                pid,
                exit_code,
            );
        }
    }
}
