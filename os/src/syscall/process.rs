
use crate::task::{
    suspend_current_and_run_next,
    exit_current_and_run_next,
    current_task,
    current_user_token,
    add_task,
};

use crate::timer::get_time_ms;

use crate::mm::{
    translated_str,
    translated_refmut,
};

use crate::loader::get_app_data_by_name;

use alloc::sync::Arc;

// 退出当前进程
pub fn sys_exit(exit_code: i32) -> ! {
    println!("[kernel] Application exited with code {}", exit_code);
    exit_current_and_run_next();
    panic!("Unreachable in sys_exit!");
}

// 主动让出 CPU
pub fn sys_yield() -> isize {
    suspend_current_and_run_next();
    0
}

// 获取系统时间
pub fn sys_get_time() -> isize {
    get_time_ms() as isize
}

// 获取当前进程 PID
pub fn sys_getpid() -> isize {
    current_task().unwrap().pid.0 as isize
}

// 创建子进程
pub fn sys_fork() -> isize {
    let current_task = current_task().unwrap();

    let new_task = current_task.fork();
    let new_pid = new_task.pid.0;

    // 修改子进程的 Trap Context
    // 子进程 fork 的返回值为 0
    let trap_cx = new_task
        .inner_exclusive_access()
        .get_trap_cx();

    trap_cx.x[10] = 0;

    // 将子进程加入任务调度队列
    add_task(new_task);

    new_pid as isize
}

// 加载并执行指定应用程序
pub fn sys_exec(path: *const u8) -> isize {
    let token = current_user_token();

    // 将用户空间字符串转换为内核字符串
    let path = translated_str(token, path);

    if let Some(data) = get_app_data_by_name(path.as_str()) {
        let task = current_task().unwrap();

        // 替换当前进程的地址空间
        task.exec(data);

        0
    } else {
        -1
    }
}

// 等待并回收子进程
pub fn sys_waitpid(
    pid: isize,
    exit_code_ptr: *mut i32,
) -> isize {
    let task = current_task().unwrap();

    // 获取当前进程控制块
    let mut inner = task.inner_exclusive_access();

    // 检查是否存在符合 PID 的子进程
    if inner.children
        .iter()
        .find(|p| {
            pid == -1 || pid as usize == p.getpid()
        })
        .is_none()
    {
        return -1;
    }

    // 查找已经退出的子进程
    let pair = inner.children
        .iter()
        .enumerate()
        .find(|(_, p)| {
            p.inner_exclusive_access().is_zombie()
                && (pid == -1 || pid as usize == p.getpid())
        });

    if let Some((idx, _)) = pair {
        // 从子进程列表中移除该进程
        let child = inner.children.remove(idx);

        // 确认子进程没有其他强引用
        assert_eq!(Arc::strong_count(&child), 1);

        let found_pid = child.getpid();

        // 获取子进程退出码
        let exit_code =
            child.inner_exclusive_access().exit_code;

        // 将退出码写入用户空间
        *translated_refmut(
            inner.memory_set.token(),
            exit_code_ptr,
        ) = exit_code;

        found_pid as isize
    } else {
        // 子进程存在，但尚未退出
        -2
    }
}
