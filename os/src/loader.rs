
use crate::task::TaskContext;
use crate::trap::TrapContext;
use crate::config::*;

// Kernel stack
#[repr(align(4096))]
#[derive(Copy, Clone)]
struct KernelStack {
    data: [u8; KERNEL_STACK_SIZE],
}

// User stack
#[repr(align(4096))]
#[derive(Copy, Clone)]
struct UserStack {
    data: [u8; USER_STACK_SIZE],
}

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
                (self.get_sp() - core::mem::size_of::<TrapContext>())
                    as *mut TrapContext;

            *trap_cx_ptr = trap_cx;

            let task_cx_ptr =
                (trap_cx_ptr as usize - core::mem::size_of::<TaskContext>())
                    as *mut TaskContext;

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

// Get the number of embedded applications.
pub fn get_num_app() -> usize {
    unsafe extern "C" {
        fn _num_app();
    }

    unsafe {
        (_num_app as *const () as *const usize).read_volatile()
    }
}

// Get the ELF binary of an application.
pub fn get_app_data(app_id: usize) -> &'static [u8] {
    unsafe extern "C" {
        fn _num_app();
    }

    let num_app_ptr = _num_app as *const () as *const usize;
    let num_app = get_num_app();

    assert!(app_id < num_app);

    let app_start = unsafe {
        core::slice::from_raw_parts(
            num_app_ptr.add(1),
            num_app + 1,
        )
    };

    unsafe {
        core::slice::from_raw_parts(
            app_start[app_id] as *const u8,
            app_start[app_id + 1] - app_start[app_id],
        )
    }
}

// Retained temporarily for compatibility with the old task manager.
// It will be replaced in the next experiment step.
fn get_base_i(app_id: usize) -> usize {
    APP_BASE_ADDRESS + app_id * APP_SIZE_LIMIT
}

pub fn init_app_cx(app_id: usize) -> &'static TaskContext {
    KERNEL_STACK[app_id].push_context(
        TrapContext::app_init_context(
            get_base_i(app_id),
            USER_STACK[app_id].get_sp(),
        ),
        TaskContext::goto_restore(),
    )
}
