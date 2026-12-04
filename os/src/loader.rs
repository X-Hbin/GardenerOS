use crate::task::TaskContext;
use crate::trap::TrapContext;
use core::arch::asm;

use crate::config::*;

// 内核栈
#[repr(align(4096))]
#[derive(Copy, Clone)]
struct KernelStack {
    data: [u8; KERNEL_STACK_SIZE],
}

// 用户栈
#[repr(align(4096))]
#[derive(Copy, Clone)]
struct UserStack {
    data: [u8; USER_STACK_SIZE],
}

// 为每个应用程序预留独立的栈空间
static KERNEL_STACK: [KernelStack; MAX_APP_NUM] = [KernelStack {
    data: [0; KERNEL_STACK_SIZE],
}; MAX_APP_NUM];

static USER_STACK: [UserStack; MAX_APP_NUM] = [UserStack {
    data: [0; USER_STACK_SIZE],
}; MAX_APP_NUM];

impl KernelStack {
    fn get_sp(&self) -> usize {
        self.data.as_ptr() as usize + KERNEL_STACK_SIZE
    }

    pub fn push_context(
        &self,
        trap_cx: TrapContext,
        task_cx: TaskContext,
    ) -> &'static mut TaskContext {
        unsafe {
            let trap_cx_ptr =
                (self.get_sp() - core::mem::size_of::<TrapContext>()) as *mut TrapContext;

            *trap_cx_ptr = trap_cx;

            let task_cx_ptr =
                (trap_cx_ptr as usize - core::mem::size_of::<TaskContext>()) as *mut TaskContext;

            *task_cx_ptr = task_cx;

            task_cx_ptr.as_mut().unwrap()
        }
    }
}

impl UserStack {
    fn get_sp(&self) -> usize {
        self.data.as_ptr() as usize + USER_STACK_SIZE
    }
}

// 计算第 app_id 个应用程序的加载地址
fn get_base_i(app_id: usize) -> usize {
    APP_BASE_ADDRESS + app_id * APP_SIZE_LIMIT
}

// 获取应用程序数量
pub fn get_num_app() -> usize {
    unsafe extern "C" {
        fn _num_app();
    }

    unsafe { (_num_app as *const () as *const usize).read_volatile() }
}

// 将所有应用程序加载到内存
pub fn load_apps() {
    unsafe extern "C" {
        fn _num_app();
    }

    let num_app_ptr = _num_app as *const () as *const usize;
    let num_app = get_num_app();

    let app_start = unsafe { core::slice::from_raw_parts(num_app_ptr.add(1), num_app + 1) };

    // 清理指令缓存
    unsafe {
        asm!("fence.i");
    }

    // 依次加载所有应用程序
    for i in 0..num_app {
        let base_i = get_base_i(i);

        // 清空应用程序的内存区域
        (base_i..base_i + APP_SIZE_LIMIT)
            .for_each(|addr| unsafe { (addr as *mut u8).write_volatile(0) });

        // 获取应用程序的二进制数据
        let src = unsafe {
            core::slice::from_raw_parts(app_start[i] as *const u8, app_start[i + 1] - app_start[i])
        };

        // 获取目标内存区域
        let dst = unsafe { core::slice::from_raw_parts_mut(base_i as *mut u8, src.len()) };

        // 复制应用程序
        dst.copy_from_slice(src);
    }
}

pub fn init_app_cx(app_id: usize) -> &'static TaskContext {
    KERNEL_STACK[app_id].push_context(
        TrapContext::app_init_context(get_base_i(app_id), USER_STACK[app_id].get_sp()),
        TaskContext::goto_restore(),
    )
}
