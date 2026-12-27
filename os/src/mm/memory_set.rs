use alloc::sync::Arc;
use lazy_static::*;
use crate::sync::UPSafeCell;

use super::{
    FrameTracker, PageTable, PageTableEntry, PTEFlags,
    PhysAddr, PhysPageNum, VirtAddr, VirtPageNum,
    VPNRange, StepByOne, frame_alloc,
};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::arch::asm;
use riscv::register::satp;
use crate::config::{
    MEMORY_END, PAGE_SIZE, TRAMPOLINE, TRAP_CONTEXT, USER_STACK_SIZE,
};

bitflags! {
    pub struct MapPermission: u8 {
        const R = 1 << 1;
        const W = 1 << 2;
        const X = 1 << 3;
        const U = 1 << 4;
    }
}

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum MapType {
    Identical,
    Framed,
}

pub struct MapArea {
    vpn_range: VPNRange,
    data_frames: BTreeMap<VirtPageNum, FrameTracker>,
    map_type: MapType,
    map_perm: MapPermission,
}

pub struct MemorySet {
    page_table: PageTable,
    areas: Vec<MapArea>,
}

impl MemorySet {
    pub fn new_bare() -> Self {
        Self {
            page_table: PageTable::new(),
            areas: Vec::new(),
        }
    }

    pub fn token(&self) -> usize {
        self.page_table.token()
    }

    pub fn insert_framed_area(
        &mut self,
        start_va: VirtAddr,
        end_va: VirtAddr,
        permission: MapPermission,
    ) {
        self.push(
            MapArea::new(
                start_va,
                end_va,
                MapType::Framed,
                permission,
            ),
            None,
        );
    }

    fn push(&mut self, mut map_area: MapArea, data: Option<&[u8]>) {
        map_area.map(&mut self.page_table);

        if let Some(data) = data {
            map_area.copy_data(&mut self.page_table, data);
        }

        self.areas.push(map_area);
    }

    // Map trampoline to its physical address.
    fn map_trampoline(&mut self) {
        unsafe extern "C" {
            fn strampoline();
        }

        self.page_table.map(
            VirtAddr::from(TRAMPOLINE).into(),
            PhysAddr::from(strampoline as *const () as usize).into(),
            PTEFlags::R | PTEFlags::X,
        );
    }

    pub fn activate(&self) {
        let satp = self.page_table.token();

        unsafe {
            satp::write(satp);
            asm!("sfence.vma");
        }
    }

    pub fn translate(&self, vpn: VirtPageNum) -> Option<PageTableEntry> {
        self.page_table.translate(vpn)
    }

    // Create the kernel address space.
    pub fn new_kernel() -> Self {
        unsafe extern "C" {
            fn stext();
            fn etext();
            fn srodata();
            fn erodata();
            fn sdata();
            fn edata();
            fn sbss_with_stack();
            fn ebss();
            fn ekernel();
        }

        let mut memory_set = Self::new_bare();

        memory_set.map_trampoline();

        println!(
            ".text [{:#x}, {:#x})",
            stext as *const () as usize,
            etext as *const () as usize
        );

        println!(
            ".rodata [{:#x}, {:#x})",
            srodata as *const () as usize,
            erodata as *const () as usize
        );

        println!(
            ".data [{:#x}, {:#x})",
            sdata as *const () as usize,
            edata as *const () as usize
        );

        println!(
            ".bss [{:#x}, {:#x})",
            sbss_with_stack as *const () as usize,
            ebss as *const () as usize
        );

        println!("mapping .text section");
        memory_set.push(
            MapArea::new(
                (stext as *const () as usize).into(),
                (etext as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R | MapPermission::X,
            ),
            None,
        );

        println!("mapping .rodata section");
        memory_set.push(
            MapArea::new(
                (srodata as *const () as usize).into(),
                (erodata as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R,
            ),
            None,
        );

        println!("mapping .data section");
        memory_set.push(
            MapArea::new(
                (sdata as *const () as usize).into(),
                (edata as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        println!("mapping .bss section");
        memory_set.push(
            MapArea::new(
                (sbss_with_stack as *const () as usize).into(),
                (ebss as *const () as usize).into(),
                MapType::Identical,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        println!("mapping physical memory");
        memory_set.push(
            MapArea::new(
                (ekernel as *const () as usize).into(),
                MEMORY_END.into(),
                MapType::Identical,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        memory_set
    }

    // Create an application address space from an ELF file.
    pub fn from_elf(elf_data: &[u8]) -> (Self, usize, usize) {
        let mut memory_set = Self::new_bare();

        memory_set.map_trampoline();

        println!(
            "[ELF DEBUG] ptr={:#x}, len={}",
            elf_data.as_ptr() as usize,
            elf_data.len()
        );

        if elf_data.len() >= 4 {
            println!(
                "[ELF DEBUG] magic={:02x} {:02x} {:02x} {:02x}",
                elf_data[0],
                elf_data[1],
                elf_data[2],
                elf_data[3]
            );
        } else {
            println!("[ELF DEBUG] ELF data too short!");
        }
        let elf = xmas_elf::ElfFile::new(elf_data)
            .expect("failed to parse ELF file");

        assert_eq!(
            elf.header.pt1.magic,
            [0x7f, 0x45, 0x4c, 0x46],
            "invalid ELF file"
        );

        let ph_count = elf.header.pt2.ph_count();
        let mut max_end_vpn: Option<VirtPageNum> = None;

        for i in 0..ph_count {
            let ph = elf.program_header(i).unwrap();

            if ph.get_type().unwrap() != xmas_elf::program::Type::Load {
                continue;
            }

            let start_va: VirtAddr =
                (ph.virtual_addr() as usize).into();

            let end_va: VirtAddr =
                ((ph.virtual_addr() + ph.mem_size()) as usize).into();

            assert!(
                start_va.aligned(),
                "ELF load segment must be page aligned"
            );

            let mut map_perm = MapPermission::U;
            let ph_flags = ph.flags();

            if ph_flags.is_read() {
                map_perm |= MapPermission::R;
            }

            if ph_flags.is_write() {
                map_perm |= MapPermission::W;
            }

            if ph_flags.is_execute() {
                map_perm |= MapPermission::X;
            }

            let map_area = MapArea::new(
                start_va,
                end_va,
                MapType::Framed,
                map_perm,
            );

            let area_end = map_area.vpn_range.get_end();

            max_end_vpn = Some(match max_end_vpn {
                Some(old) if old > area_end => old,
                _ => area_end,
            });

            let offset = ph.offset() as usize;
            let file_size = ph.file_size() as usize;
            let data_end = offset
                .checked_add(file_size)
                .expect("ELF segment size overflow");

            assert!(data_end <= elf_data.len());

            memory_set.push(
                map_area,
                Some(&elf_data[offset..data_end]),
            );
        }

        let max_end_vpn =
            max_end_vpn.expect("ELF contains no loadable segment");

        // Allocate user stack, leaving one guard page.
        let max_end_va: VirtAddr = max_end_vpn.into();

        let user_stack_bottom =
            usize::from(max_end_va) + PAGE_SIZE;

        let user_stack_top =
            user_stack_bottom + USER_STACK_SIZE;

        memory_set.push(
            MapArea::new(
                user_stack_bottom.into(),
                user_stack_top.into(),
                MapType::Framed,
                MapPermission::R | MapPermission::W | MapPermission::U,
            ),
            None,
        );

        // Allocate TrapContext area.
        memory_set.push(
            MapArea::new(
                TRAP_CONTEXT.into(),
                TRAMPOLINE.into(),
                MapType::Framed,
                MapPermission::R | MapPermission::W,
            ),
            None,
        );

        (
            memory_set,
            user_stack_top,
            elf.header.pt2.entry_point() as usize,
        )
    }

    pub fn from_existed_user(&self) -> Self {
        // 创建新的用户地址空间
        let mut memory_set = Self::new_bare();

        // 映射 trampoline
        memory_set.map_trampoline();

        // 遍历父进程的所有内存区域
        for area in self.areas.iter() {

            // 在子进程中创建相同的虚拟地址区域
            let new_area = MapArea::new(
                area.vpn_range.get_start().into(),
                area.vpn_range.get_end().into(),
                area.map_type,
                area.map_perm,
            );

            // 分配子进程自己的物理页面
            memory_set.push(new_area, None);

            // 逐页复制父进程的物理内存内容
            for vpn in area.vpn_range {
                let src_ppn = self
                    .translate(vpn)
                    .unwrap()
                    .ppn();

                let dst_ppn = memory_set
                    .translate(vpn)
                    .unwrap()
                    .ppn();

                // 将父进程页面的内容复制到子进程
                dst_ppn.get_bytes_array()
                    .copy_from_slice(src_ppn.get_bytes_array());
            }
        }

        memory_set
    }

    /// Remove a memory area according to its starting virtual page number.
    pub fn remove_area_with_start_vpn(
        &mut self,
        start_vpn: VirtPageNum,
    ) {
        if let Some(idx) = self.areas.iter().position(
            |area| area.vpn_range.get_start() == start_vpn
        ) {
            let mut area = self.areas.remove(idx);

            // Unmap all pages and release their physical frames.
            area.unmap(&mut self.page_table);
        }
    }
}

impl MapArea {
    pub fn new(
        start_va: VirtAddr,
        end_va: VirtAddr,
        map_type: MapType,
        map_perm: MapPermission,
    ) -> Self {
        let start_vpn = start_va.floor();
        let end_vpn = end_va.ceil();

        Self {
            vpn_range: VPNRange::new(start_vpn, end_vpn),
            data_frames: BTreeMap::new(),
            map_type,
            map_perm,
        }
    }

    pub fn map_one(
        &mut self,
        page_table: &mut PageTable,
        vpn: VirtPageNum,
    ) {
        let ppn = match self.map_type {
            MapType::Identical => PhysPageNum(vpn.0),

            MapType::Framed => {
                let frame = frame_alloc().unwrap();
                let ppn = frame.ppn;
                self.data_frames.insert(vpn, frame);
                ppn
            }
        };

        let pte_flags =
            PTEFlags::from_bits(self.map_perm.bits()).unwrap();

        page_table.map(vpn, ppn, pte_flags);
    }

    #[allow(unused)]
    pub fn unmap_one(
        &mut self,
        page_table: &mut PageTable,
        vpn: VirtPageNum,
    ) {
        if self.map_type == MapType::Framed {
            self.data_frames.remove(&vpn);
        }

        page_table.unmap(vpn);
    }

    pub fn map(&mut self, page_table: &mut PageTable) {
        for vpn in self.vpn_range {
            self.map_one(page_table, vpn);
        }
    }

    #[allow(unused)]
    pub fn unmap(&mut self, page_table: &mut PageTable) {
        for vpn in self.vpn_range {
            self.unmap_one(page_table, vpn);
        }
    }

    // Copy ELF segment data into allocated physical frames.
    pub fn copy_data(
        &mut self,
        page_table: &mut PageTable,
        data: &[u8],
    ) {
        assert_eq!(self.map_type, MapType::Framed);

        if data.is_empty() {
            return;
        }

        let start_vpn = self.vpn_range.get_start();
        let end_vpn = self.vpn_range.get_end();

        let page_count = end_vpn.0 - start_vpn.0;

        assert!(
            data.len() <= page_count * PAGE_SIZE,
            "ELF data exceeds allocated area"
        );

        let mut current_vpn = start_vpn;

        for chunk in data.chunks(PAGE_SIZE) {
            let pte = page_table
                .translate(current_vpn)
                .expect("missing page table entry");

            let dst = &mut pte.ppn().get_bytes_array()[..chunk.len()];

            dst.copy_from_slice(chunk);

            current_vpn.step();
        }
    }
}

// Test kernel and application address spaces.
pub fn memory_set_test() {
    unsafe extern "C" {
        fn stext();
    }

    {
        let kernel_space = MemorySet::new_kernel();

        let text_vpn =
            VirtAddr::from(stext as *const () as usize).floor();

        let text_pte = kernel_space
            .translate(text_vpn)
            .expect("kernel text not mapped");

        assert!(text_pte.executable());

        let trampoline_pte = kernel_space
            .translate(VirtAddr::from(TRAMPOLINE).floor())
            .expect("trampoline not mapped");

        assert!(trampoline_pte.executable());

        println!("kernel address space test passed!");
    }

    let num_app = crate::loader::get_num_app();

    for app_id in 0..num_app {
        let elf_data = crate::loader::get_app_data(app_id);

        let (memory_set, user_sp, entry) =
            MemorySet::from_elf(elf_data);

        let entry_pte = memory_set
            .translate(VirtAddr::from(entry).floor())
            .expect("application entry not mapped");

        assert!(entry_pte.executable());
        assert!(entry_pte.flags().contains(PTEFlags::U));

        let stack_pte = memory_set
            .translate(VirtAddr::from(user_sp - 1).floor())
            .expect("user stack not mapped");

        assert!(stack_pte.writable());
        assert!(stack_pte.flags().contains(PTEFlags::U));

        let trap_pte = memory_set
            .translate(VirtAddr::from(TRAP_CONTEXT).floor())
            .expect("TrapContext area not mapped");

        assert!(trap_pte.writable());

        println!(
            "application {} address space test passed!",
            app_id
        );
    }

    println!("memory_set_test passed!");
}

lazy_static! {
    pub static ref KERNEL_SPACE: Arc<UPSafeCell<MemorySet>> =
        Arc::new(unsafe {
            UPSafeCell::new(MemorySet::new_kernel())
        });
}

pub fn remap_test() {
    unsafe extern "C" {
        fn stext();
        fn etext();
        fn srodata();
        fn erodata();
        fn sdata();
        fn edata();
    }

    let kernel_space = KERNEL_SPACE.exclusive_access();

    let mid_text: VirtAddr = (
        (stext as *const () as usize
            + etext as *const () as usize) / 2
    ).into();

    let mid_rodata: VirtAddr = (
        (srodata as *const () as usize
            + erodata as *const () as usize) / 2
    ).into();

    let mid_data: VirtAddr = (
        (sdata as *const () as usize
            + edata as *const () as usize) / 2
    ).into();

    assert_eq!(
        kernel_space.page_table
            .translate(mid_text.floor()).unwrap().writable(),
        false
    );

    assert_eq!(
        kernel_space.page_table
            .translate(mid_rodata.floor()).unwrap().writable(),
        false
    );

    assert_eq!(
        kernel_space.page_table
            .translate(mid_data.floor()).unwrap().executable(),
        false
    );

    println!("remap_test passed!");
}