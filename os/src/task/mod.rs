mod context;
mod manager;
mod pid;
mod processor;
mod switch;
mod task;

use alloc::sync::Arc;
use lazy_static::*;

use crate::loader::get_app_data_by_name;

pub use self::context::TaskContext;
pub use self::switch::__switch;

pub use self::task::{TaskControlBlock, TaskStatus};

pub use self::pid::{KernelStack, PidHandle, pid_alloc};

pub use self::manager::{add_task, fetch_task};

pub use self::processor::{
    current_task, current_trap_cx, current_user_token, run_tasks, schedule, take_current_task,
};

/// 全局初始进程
lazy_static! {
    pub static ref INITPROC: Arc<TaskControlBlock> = Arc::new(TaskControlBlock::new(
        get_app_data_by_name("initproc").unwrap()
    ));
}

/// 将初始进程加入任务管理器
pub fn add_initproc() {
    add_task(INITPROC.clone());
}

/// 暂停当前进程并运行下一个进程
pub fn suspend_current_and_run_next() {
    let task = take_current_task().unwrap();

    let mut task_inner = task.inner_exclusive_access();

    let task_cx_ptr = &mut task_inner.task_cx as *mut TaskContext;

    task_inner.task_status = TaskStatus::Ready;

    drop(task_inner);

    add_task(task);

    schedule(task_cx_ptr);
}

/// 退出当前进程并运行下一个进程
pub fn exit_current_and_run_next(exit_code: i32) -> ! {
    // 从处理器中取出当前进程
    let task = take_current_task().unwrap();

    // 独占访问当前进程控制块
    let mut task_inner = task.inner_exclusive_access();

    // 1. 将进程状态设置为 Zombie
    task_inner.task_status = TaskStatus::Zombie;

    // 2. 记录进程退出码
    task_inner.exit_code = exit_code;

    // 3. 将当前进程的子进程托管给 INITPROC
    {
        let mut initproc_inner = INITPROC.inner_exclusive_access();

        for child in task_inner.children.iter() {
            // 修改子进程的父进程
            child.inner_exclusive_access().parent =
                Some(Arc::downgrade(&INITPROC));

            // 将子进程加入 INITPROC 的子进程列表
            initproc_inner.children.push(child.clone());
        }
    }

    // 清空当前进程的子进程列表
    task_inner.children.clear();

    // 4. 回收当前进程的用户空间页面
    task_inner.memory_set.recycle_data_pages();

    // 释放当前进程控制块的独占访问
    drop(task_inner);

    // 5. 释放当前进程的引用
    drop(task);

    // 6. 切换到空闲任务，等待调度下一个进程
    let mut unused = TaskContext::zero_init();

    schedule(&mut unused as *mut TaskContext);

    loop {}
}
