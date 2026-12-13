use riscv::register::sstatus::{self, SPP, Sstatus};

#[repr(C)]
pub struct TrapContext {
    pub x: [usize; 32],
    pub sstatus: Sstatus,
    pub sepc: usize,
}

impl TrapContext {
    // Set user stack pointer
    pub fn set_sp(&mut self, sp: usize) {
        self.x[2] = sp;
    }

    // Initialize TrapContext for an application
    pub fn app_init_context(entry: usize, sp: usize) -> Self {
        let mut sstatus = sstatus::read();

        // Set previous privilege mode to User mode
        sstatus.set_spp(SPP::User);
        sstatus.set_spie(true);

        let mut cx = Self {
            x: [0; 32],
            sstatus,
            sepc: entry,
        };

        cx.set_sp(sp);

        cx
    }
}
