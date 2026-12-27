mod address;
mod frame_allocator;
mod heap_allocator;
mod page_table;
mod memory_set;

pub use address::{
    PhysAddr,
    PhysPageNum,
    StepByOne,
    VPNRange,
    VirtAddr,
    VirtPageNum,
};

pub use frame_allocator::{
    FrameTracker,
    frame_alloc,
};

pub use page_table::{
    PTEFlags,
    PageTable,
    PageTableEntry,
    translated_byte_buffer,
    translated_str,
    translated_refmut,
};

pub use memory_set::{
    MapPermission,
    MemorySet,
    KERNEL_SPACE,
    remap_test,
};

pub fn init() {
    heap_allocator::init_heap();

    frame_allocator::init_frame_allocator();

    // 激活内核地址空间
    KERNEL_SPACE.exclusive_access().activate();
}

pub fn memory_set_test() {
    memory_set::memory_set_test();
}