mod context;
mod switch;
mod task;
mod pid;
mod manager;
mod processor;

use alloc::sync::Arc;
use lazy_static::*;

use crate::loader::get_app_data_by_name;

pub use self::context::TaskContext;
pub use self::switch::__switch;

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

/// 全局初始进程
lazy_static! {
    pub static ref INITPROC: Arc<TaskControlBlock> = Arc::new(
        TaskControlBlock::new(
            get_app_data_by_name("initproc").unwrap()
        )
    );
}

/// 将初始进程加入任务管理器
pub fn add_initproc() {
    add_task(INITPROC.clone());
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
