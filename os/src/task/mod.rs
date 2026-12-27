
mod context;
mod switch;
pub use self::switch::__switch;

mod task;
mod pid;
mod manager;
mod processor;

use alloc::sync::Arc;

use crate::loader::{get_num_app, get_app_data};

pub use self::context::TaskContext;

pub use self::task::{
    TaskControlBlock,
    TaskStatus,
};

pub use self::pid::{
    pid_alloc,
    PidHandle,
    KernelStack,
};

pub use self::manager::{
    add_task,
    fetch_task,
};

pub use self::processor::{
    run_tasks,
    take_current_task,
    current_task,
    current_user_token,
    current_trap_cx,
    schedule,
};

/// 初始化并运行当前阶段的所有应用
/// Step 8 将改为使用 initproc 初始化进程
pub fn run_first_task() -> ! {
    for i in 0..get_num_app() {
        let task = Arc::new(
            TaskControlBlock::new(get_app_data(i))
        );

        add_task(task);
    }

    run_tasks();
}

/// 暂停当前进程并运行下一个进程
pub fn suspend_current_and_run_next() {
    let task = take_current_task().unwrap();

    let mut task_inner = task.inner_exclusive_access();

    let task_cx_ptr =
        &mut task_inner.task_cx as *mut TaskContext;

    task_inner.task_status = TaskStatus::Ready;

    drop(task_inner);

    add_task(task);

    schedule(task_cx_ptr);
}

/// 退出当前进程并运行下一个进程
pub fn exit_current_and_run_next() -> ! {
    let task = take_current_task().unwrap();

    let mut task_inner = task.inner_exclusive_access();

    task_inner.task_status = TaskStatus::Zombie;

    drop(task_inner);

    drop(task);

    let mut unused = TaskContext::zero_init();

    schedule(&mut unused as *mut TaskContext);

    loop {}
}
