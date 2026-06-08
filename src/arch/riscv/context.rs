// 任务上下文和陷阱上下文

#[repr(C)]
#[derive(Debug, Clone)]
pub struct TaskContext {
    pub sp: usize,
    pub ra: usize,
    pub s: [usize; 12],
    pub fs: [u64; 32],
    pub fcsr: u32,
    pub satp: usize,
    pub trap_ctx: Option<TrapContext>,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TrapContext {
    pub x: [usize; 32],
    pub sstatus: usize,
    pub sepc: usize,
    pub scause: usize,
    pub stval: usize,
    pub kernel_satp: usize,
    pub kernel_sp: usize,
    pub trap_handler: usize,
}

impl TaskContext {
    pub const fn empty() -> Self {
        Self { sp: 0, ra: 0, s: [0; 12], fs: [0; 32], fcsr: 0, satp: 0, trap_ctx: None }
    }

    pub fn new(entry: usize, stack_top: usize, satp: usize) -> Self {
        let mut ctx = Self::empty();
        ctx.sp = stack_top;
        ctx.ra = entry;
        ctx.satp = satp;
        ctx
    }
}

impl TrapContext {
    pub fn new_user(ustack_top: usize, entry: usize, kernel_sp: usize, kernel_satp: usize, trap_handler: usize) -> Self {
        let mut tc = Self {
            x: [0; 32],
            sstatus: 0,
            sepc: entry,
            scause: 0,
            stval: 0,
            kernel_satp,
            kernel_sp,
            trap_handler,
        };
        // 设置用户栈指针
        tc.x[2] = ustack_top;
        // sstatus: SPP=User, SPIE=1, FS=Dirty
        tc.sstatus = (1 << 8) | (1 << 5) | (0b11 << 13);
        tc
    }

    pub fn sepc(&self) -> usize { self.sepc }
    pub fn set_sepc(&mut self, sepc: usize) { self.sepc = sepc; }
    pub fn x(&self, idx: usize) -> usize { self.x[idx] }
    pub fn x_mut(&mut self, idx: usize) -> &mut usize { &mut self.x[idx] }
}
