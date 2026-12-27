
use crate::mm::{
    MemorySet,
    PhysPageNum,
    KERNEL_SPACE,
    VirtAddr,
};

use crate::trap::{
    TrapContext,
    trap_handler,
};

use crate::config::TRAP_CONTEXT;
use crate::sync::UPSafeCell;

use core::cell::RefMut;
use alloc::sync::{Arc, Weak};
use alloc::vec::Vec;

use super::{
    TaskContext,
    PidHandle,
    pid_alloc,
    KernelStack,
};

/// 进程状态
#[derive(Copy, Clone, PartialEq)]
pub enum TaskStatus {
    Ready,
    Running,
    Zombie,
}

/// 进程控制块：不可变字段与可变字段分离
pub struct TaskControlBlock {
    // 不可变部分
    pub pid: PidHandle,
    pub kernel_stack: KernelStack,

    // 可变部分
    inner: UPSafeCell<TaskControlBlockInner>,
}

/// 进程控制块内部数据
pub struct TaskControlBlockInner {
    pub trap_cx_ppn: PhysPageNum,
    pub base_size: usize,
    pub task_cx: TaskContext,
    pub task_status: TaskStatus,
    pub memory_set: MemorySet,
    pub parent: Option<Weak<TaskControlBlock>>,
    pub children: Vec<Arc<TaskControlBlock>>,
    pub exit_code: i32,
}

impl TaskControlBlockInner {
    /// 获取用户态 TrapContext
    pub fn get_trap_cx(&self) -> &'static mut TrapContext {
        self.trap_cx_ppn.get_mut()
    }

    /// 获取用户地址空间页表标识
    pub fn get_user_token(&self) -> usize {
        self.memory_set.token()
    }

    fn get_status(&self) -> TaskStatus {
        self.task_status
    }

    /// 判断进程是否已经退出
    pub fn is_zombie(&self) -> bool {
        self.get_status() == TaskStatus::Zombie
    }
}

impl TaskControlBlock {
    /// 独占访问 PCB 内部数据
    pub fn inner_exclusive_access(
        &self,
    ) -> RefMut<'_, TaskControlBlockInner> {
        self.inner.exclusive_access()
    }

    /// 创建一个新进程
    pub fn new(elf_data: &[u8]) -> Self {
        // 根据 ELF 文件创建用户地址空间
        let (memory_set, user_sp, entry_point) =
            MemorySet::from_elf(elf_data);

        // 获取 TrapContext 对应的物理页帧
        let trap_cx_ppn = memory_set
            .translate(VirtAddr::from(TRAP_CONTEXT).floor())
            .unwrap()
            .ppn();

        // 分配 PID 和内核栈
        let pid_handle = pid_alloc();
        let kernel_stack = KernelStack::new(&pid_handle);
        let kernel_stack_top = kernel_stack.get_top();

        // 初始化进程控制块
        let task_control_block = Self {
            pid: pid_handle,
            kernel_stack,
            inner: unsafe {
                UPSafeCell::new(TaskControlBlockInner {
                    trap_cx_ppn,
                    base_size: user_sp,
                    task_cx: TaskContext::goto_trap_return(
                        kernel_stack_top,
                    ),
                    task_status: TaskStatus::Ready,
                    memory_set,
                    parent: None,
                    children: Vec::new(),
                    exit_code: 0,
                })
            },
        };

        // 初始化用户态 TrapContext
        let trap_cx = task_control_block
            .inner_exclusive_access()
            .get_trap_cx();

        *trap_cx = TrapContext::app_init_context(
            entry_point,
            user_sp,
            KERNEL_SPACE.exclusive_access().token(),
            kernel_stack_top,
            trap_handler as *const () as usize,
        );

        task_control_block
    }

    /// 使用新的 ELF 程序替换当前进程
    pub fn exec(&self, elf_data: &[u8]) {
        // 创建新程序的地址空间
        let (memory_set, user_sp, entry_point) =
            MemorySet::from_elf(elf_data);

        let trap_cx_ppn = memory_set
            .translate(VirtAddr::from(TRAP_CONTEXT).floor())
            .unwrap()
            .ppn();

        // 替换原有地址空间
        let mut inner = self.inner_exclusive_access();

        inner.memory_set = memory_set;
        inner.trap_cx_ppn = trap_cx_ppn;
        inner.base_size = user_sp;

        // 重新初始化 TrapContext
        let trap_cx = inner.get_trap_cx();

        *trap_cx = TrapContext::app_init_context(
            entry_point,
            user_sp,
            KERNEL_SPACE.exclusive_access().token(),
            self.kernel_stack.get_top(),
            trap_handler as *const () as usize,
        );
    }

    /// 创建当前进程的子进程
    pub fn fork(
        self: &Arc<TaskControlBlock>,
    ) -> Arc<TaskControlBlock> {
        // 独占访问父进程
        let mut parent_inner = self.inner_exclusive_access();

        // 复制父进程的用户地址空间
        let memory_set =
            parent_inner.memory_set.from_existed_user();

        let trap_cx_ppn = memory_set
            .translate(VirtAddr::from(TRAP_CONTEXT).floor())
            .unwrap()
            .ppn();

        // 分配子进程 PID 和内核栈
        let pid_handle = pid_alloc();
        let kernel_stack = KernelStack::new(&pid_handle);
        let kernel_stack_top = kernel_stack.get_top();

        // 创建子进程 PCB
        let task_control_block = Arc::new(Self {
            pid: pid_handle,
            kernel_stack,
            inner: unsafe {
                UPSafeCell::new(TaskControlBlockInner {
                    trap_cx_ppn,
                    base_size: parent_inner.base_size,
                    task_cx: TaskContext::goto_trap_return(
                        kernel_stack_top,
                    ),
                    task_status: TaskStatus::Ready,
                    memory_set,
                    parent: Some(Arc::downgrade(self)),
                    children: Vec::new(),
                    exit_code: 0,
                })
            },
        });

        // 将子进程加入父进程的子进程列表
        parent_inner.children.push(task_control_block.clone());

        // 更新子进程 TrapContext 中的内核栈顶
        let trap_cx = task_control_block
            .inner_exclusive_access()
            .get_trap_cx();

        trap_cx.kernel_sp = kernel_stack_top;

        task_control_block
    }

    /// 获取当前进程 PID
    pub fn getpid(&self) -> usize {
        self.pid.0
    }
}
