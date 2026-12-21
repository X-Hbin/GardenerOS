mod address;
mod frame_allocator;
mod heap_allocator;
mod page_table;

pub use address::{PhysAddr, PhysPageNum, StepByOne, VPNRange, VirtAddr, VirtPageNum};

pub use frame_allocator::{FrameTracker, frame_alloc};

pub use page_table::{PTEFlags, PageTable, PageTableEntry};

pub fn init() {
    heap_allocator::init_heap();
    heap_allocator::heap_test();

    frame_allocator::init_frame_allocator();
    frame_allocator::frame_allocator_test();
}
