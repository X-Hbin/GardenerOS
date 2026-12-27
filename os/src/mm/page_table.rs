use super::{
    FrameTracker,
    PhysPageNum,
    VirtPageNum,
    VirtAddr,
    StepByOne,
    frame_alloc,
};

use alloc::vec;
use alloc::vec::Vec;
use alloc::string::String;

bitflags! {
    pub struct PTEFlags: u8 {
        const V = 1 << 0;
        const R = 1 << 1;
        const W = 1 << 2;
        const X = 1 << 3;
        const U = 1 << 4;
        const G = 1 << 5;
        const A = 1 << 6;
        const D = 1 << 7;
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct PageTableEntry {
    pub bits: usize,
}

impl PageTableEntry {
    pub fn new(ppn: PhysPageNum, flags: PTEFlags) -> Self {
        PageTableEntry {
            bits: ppn.0 << 10 | flags.bits() as usize,
        }
    }

    pub fn empty() -> Self {
        PageTableEntry { bits: 0 }
    }

    pub fn ppn(&self) -> PhysPageNum {
        (self.bits >> 10 & ((1usize << 44) - 1)).into()
    }

    pub fn flags(&self) -> PTEFlags {
        PTEFlags::from_bits(self.bits as u8).unwrap()
    }

    pub fn is_valid(&self) -> bool {
        (self.flags() & PTEFlags::V) != PTEFlags::empty()
    }

    pub fn readable(&self) -> bool {
        (self.flags() & PTEFlags::R) != PTEFlags::empty()
    }

    pub fn writable(&self) -> bool {
        (self.flags() & PTEFlags::W) != PTEFlags::empty()
    }

    pub fn executable(&self) -> bool {
        (self.flags() & PTEFlags::X) != PTEFlags::empty()
    }
}

pub struct PageTable {
    root_ppn: PhysPageNum,
    frames: Vec<FrameTracker>,
}

impl PageTable {
    // 创建一个新的三级页表
    pub fn new() -> Self {
        let frame = frame_alloc().unwrap();

        PageTable {
            root_ppn: frame.ppn,
            frames: vec![frame],
        }
    }

    // 查找页表项，如果中间页表不存在则创建
    fn find_pte_create(&mut self, vpn: VirtPageNum) -> Option<&mut PageTableEntry> {
        let idxs = vpn.indexes();
        let mut ppn = self.root_ppn;

        let mut result: Option<&mut PageTableEntry> = None;

        for i in 0..3 {
            let pte = &mut ppn.get_pte_array()[idxs[i]];

            if i == 2 {
                result = Some(pte);
                break;
            }

            if !pte.is_valid() {
                let frame = frame_alloc().unwrap();

                *pte = PageTableEntry::new(frame.ppn, PTEFlags::V);

                self.frames.push(frame);
            }

            ppn = pte.ppn();
        }

        result
    }

    // 建立虚拟页号到物理页号的映射
    #[allow(unused)]
    pub fn map(&mut self, vpn: VirtPageNum, ppn: PhysPageNum, flags: PTEFlags) {
        let pte = self.find_pte_create(vpn).unwrap();

        assert!(!pte.is_valid(), "vpn {:?} is mapped before mapping", vpn);

        *pte = PageTableEntry::new(ppn, flags | PTEFlags::V);
    }

    // 解除虚拟页号到物理页号的映射
    #[allow(unused)]
    pub fn unmap(&mut self, vpn: VirtPageNum) {
        let pte = self.find_pte_create(vpn).unwrap();

        assert!(pte.is_valid(), "vpn {:?} is invalid before unmapping", vpn);

        *pte = PageTableEntry::empty();
    }

    // 根据 SATP 寄存器的值恢复页表
    pub fn from_token(satp: usize) -> Self {
        Self {
            root_ppn: PhysPageNum::from(satp & ((1usize << 44) - 1)),
            frames: Vec::new(),
        }
    }

    // 查询已有页表项
    fn find_pte(&self, vpn: VirtPageNum) -> Option<&PageTableEntry> {
        let idxs = vpn.indexes();
        let mut ppn = self.root_ppn;

        let mut result: Option<&PageTableEntry> = None;

        for i in 0..3 {
            let pte = &ppn.get_pte_array()[idxs[i]];

            if i == 2 {
                result = Some(pte);
                break;
            }

            if !pte.is_valid() {
                return None;
            }

            ppn = pte.ppn();
        }

        result
    }

    // 查询虚拟页号对应的页表项
    pub fn translate(&self, vpn: VirtPageNum) -> Option<PageTableEntry> {
        self.find_pte(vpn).map(|pte| pte.clone())
    }

    // 获取页表对应的 SATP 值
    pub fn token(&self) -> usize {
        8usize << 60 | self.root_ppn.0
    }
}

/// Translate a buffer in user space to kernel-accessible physical slices.
pub fn translated_byte_buffer(
    token: usize,
    ptr: *const u8,
    len: usize,
) -> Vec<&'static mut [u8]> {

    let page_table = PageTable::from_token(token);

    let mut start = ptr as usize;
    let end = start + len;

    let mut buffers = Vec::new();

    while start < end {
        let start_va = VirtAddr::from(start);
        let mut vpn = start_va.floor();

        let ppn = page_table
            .translate(vpn)
            .unwrap()
            .ppn();

        vpn.step();

        let mut end_va: VirtAddr = vpn.into();

        end_va = end_va.min(VirtAddr::from(end));

        if end_va.page_offset() == 0 {
            buffers.push(
                &mut ppn.get_bytes_array()[start_va.page_offset()..]
            );
        } else {
            buffers.push(
                &mut ppn.get_bytes_array()
                    [start_va.page_offset()..end_va.page_offset()]
            );
        }

        start = end_va.into();
    }

    buffers
}

// 将用户空间字符串转换为内核空间 String
pub fn translated_str(
    token: usize,
    ptr: *const u8,
) -> String {
    let page_table = PageTable::from_token(token);

    let mut string = String::new();
    let mut current = ptr as usize;

    loop {
        let va = VirtAddr::from(current);
        let vpn = va.floor();

        let ppn = page_table
            .translate(vpn)
            .unwrap()
            .ppn();

        let ch = ppn.get_bytes_array()[va.page_offset()];

        if ch == 0 {
            break;
        }

        string.push(ch as char);
        current += 1;
    }

    string
}

// 将用户空间指针转换为内核可以访问的可变引用
pub fn translated_refmut<T>(
    token: usize,
    ptr: *mut T,
) -> &'static mut T
where
    T: Sized,
{
    let page_table = PageTable::from_token(token);

    let va = VirtAddr::from(ptr as usize);
    let vpn = va.floor();

    let ppn = page_table
        .translate(vpn)
        .unwrap()
        .ppn();

    let ptr = unsafe {
        ppn.get_bytes_array()
            .as_mut_ptr()
            .add(va.page_offset()) as *mut T
    };

    unsafe {
        &mut *ptr
    }
}