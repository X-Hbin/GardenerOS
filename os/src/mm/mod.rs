mod address;
mod heap_allocator;

pub use address::{PhysAddr, PhysPageNum, StepByOne, VPNRange, VirtAddr, VirtPageNum};

pub fn init() {
    heap_allocator::init_heap();
    heap_allocator::heap_test();
}
