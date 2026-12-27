
use super::{
    TaskContext,
    TaskControlBlock,
    TaskStatus,
    fetch_task,
    __switch,
};

use alloc::sync::Arc;
use lazy_static::*;
use crate::trap::TrapContext;
use crate::sync::UPSafeCell;

/// 处理器管理结构
pub struct Processor {
    // 当前正在 CPU 上运行的进程
    current: Option<Arc<TaskControlBlock>>,

    // 空闲任务的上下文
    idle_task_cx: TaskContext,
}

impl Processor {
    pub fn new() -> Self {
        Self {
            current: None,
            idle_task_cx: TaskContext::zero_init(),
        }
    }

    // 获取空闲任务上下文的指针
    fn get_idle_task_cx_ptr(&mut self) -> *mut TaskContext {
        &mut self.idle_task_cx as *mut _
    }

    // 取出当前进程
    pub fn take_current(&mut self) -> Option<Arc<TaskControlBlock>> {
        self.current.take()
    }

    // 获取当前进程
    pub fn current(&self) -> Option<Arc<TaskControlBlock>> {
        self.current.as_ref().map(|task| Arc::clone(task))
    }
}

// 全局处理器管理器
lazy_static! {
    pub static ref PROCESSOR: UPSafeCell<Processor> = unsafe {
        UPSafeCell::new(Processor::new())
    };
}

/// 处理器调度循环
pub fn run_tasks() -> ! {
    loop {
        let mut processor = PROCESSOR.exclusive_access();

        if let Some(task) = fetch_task() {
            let idle_task_cx_ptr =
                processor.get_idle_task_cx_ptr();

            // 独占访问即将运行的进程
            let mut task_inner =
                task.inner_exclusive_access();

            let next_task_cx_ptr =
                &task_inner.task_cx as *const TaskContext;

            // 修改进程状态
            task_inner.task_status = TaskStatus::Running;

            drop(task_inner);

            // 将进程设置为当前运行进程
            processor.current = Some(task);

            drop(processor);

            // 从空闲任务切换到进程
            unsafe {
                __switch(
                    idle_task_cx_ptr,
                    next_task_cx_ptr,
                );
            }
        }
    }
}

/// 取出当前运行的进程
pub fn take_current_task() -> Option<Arc<TaskControlBlock>> {
    PROCESSOR.exclusive_access().take_current()
}

/// 获取当前运行的进程
pub fn current_task() -> Option<Arc<TaskControlBlock>> {
    PROCESSOR.exclusive_access().current()
}

/// 获取当前进程的用户地址空间 token
pub fn current_user_token() -> usize {
    let task = current_task().unwrap();

    let token = task
        .inner_exclusive_access()
        .get_user_token();

    token
}

/// 获取当前进程的 TrapContext
pub fn current_trap_cx() -> &'static mut TrapContext {
    current_task()
        .unwrap()
        .inner_exclusive_access()
        .get_trap_cx()
}

/// 从当前进程切换回空闲任务
pub fn schedule(switched_task_cx_ptr: *mut TaskContext) {
    let mut processor = PROCESSOR.exclusive_access();

    let idle_task_cx_ptr =
        processor.get_idle_task_cx_ptr();

    drop(processor);

    unsafe {
        __switch(
            switched_task_cx_ptr,
            idle_task_cx_ptr,
        );
    }
}
