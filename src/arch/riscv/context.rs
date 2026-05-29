//! Task context save/restore for RISC-V 64-bit
//!
//! Defines the register state saved during a context switch.
//! Layout matches the switch assembly in switch.S.

use riscv::register::sstatus;

/// Saved registers during a context switch
///
/// This structure captures the complete CPU state of a task.
/// The order of fields matches the assembly routines in switch.S.
#[repr(C)]
#[derive(Debug, Clone)]
pub struct TaskContext {
    /// Stack pointer (sp / x2)
    pub sp: usize,
    /// Saved return address (ra / x1)
    pub ra: usize,
    /// Saved registers x3-x31 (gp, tp, t0-t6, a0-a7, s0-s11)
    pub s: [usize; 12],
    /// FPU registers (f0-f31) - lazily saved
    pub fs: [u64; 32],
    /// Floating-point control and status register
    pub fcsr: u32,
    /// Supervisor address translation and protection (satp)
    pub satp: usize,
    /// Current trap vector
    pub trap_ctx: Option<TrapContext>,
}

/// Saved trap frame during interrupt/exception handling
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct TrapContext {
    /// General purpose registers
    pub x: [usize; 32],
    /// Supervisor status register
    pub sstatus: usize,
    /// Supervisor exception program counter
    pub sepc: usize,
    /// Supervisor trap cause
    pub scause: usize,
    /// Supervisor trap value
    pub stval: usize,
    /// Kernel address space root page table
    pub kernel_satp: usize,
    /// Kernel stack pointer
    pub kernel_sp: usize,
    /// Trap handler address
    pub trap_handler: usize,
}

impl TaskContext {
    /// Create an empty task context (zero-initialized)
    pub const fn empty() -> Self {
        Self {
            sp: 0,
            ra: 0,
            s: [0; 12],
            fs: [0; 32],
            fcsr: 0,
            satp: 0,
            trap_ctx: None,
        }
    }

    /// Create a new task context pointing to the given entry function
    /// with the specified stack and page table
    pub fn new(entry: usize, stack_top: usize, satp: usize) -> Self {
        let mut ctx = Self::empty();
        ctx.sp = stack_top;
        ctx.ra = entry;
        ctx.satp = satp;
        ctx.s[0] = 0; // fp
        ctx.s[1] = 0; // s1
        // Initialize fcsr to round-to-nearest (default)
        ctx.fcsr = 0;
        ctx
    }

    /// Get the stack pointer
    pub fn sp(&self) -> usize {
        self.sp
    }

    /// Set the satp register (page table root)
    pub fn set_satp(&mut self, satp: usize) {
        self.satp = satp;
    }
}

impl TrapContext {
    /// Create a new trap context with kernel return information
    pub fn new(
        entry: usize,
        stack_top: usize,
        kernel_satp: usize,
        trap_handler: usize,
    ) -> Self {
        let mut tc = TrapContext {
            x: [0; 32],
            sstatus: 0,
            sepc: entry,
            scause: 0,
            stval: 0,
            kernel_satp,
            kernel_sp: stack_top,
            trap_handler,
        };

        // Set sstatus: previous mode = supervisor, interrupts enabled
        let mut sstatus_val = sstatus::read();
        sstatus_val.set_spp(sstatus::SPP::Supervisor);
        sstatus_val.set_spie(true);
        tc.sstatus = sstatus_val.bits();

        // Set stack pointer (x2)
        tc.x[2] = stack_top;
        tc
    }

    /// Create a trap context for a user space program entry
    pub fn new_user(
        ustack_top: usize,
        entry: usize,
        kernel_sp: usize,
        kernel_satp: usize,
        trap_handler: usize,
    ) -> Self {
        let mut tc = TrapContext {
            x: [0; 32],
            sstatus: 0,
            sepc: entry,
            scause: 0,
            stval: 0,
            kernel_satp,
            kernel_sp,
            trap_handler,
        };

        // Set sstatus: previous mode = user, interrupts enabled
        let mut sstatus_val = sstatus::read();
        sstatus_val.set_spp(sstatus::SPP::User);
        sstatus_val.set_spie(true);
        tc.sstatus = sstatus_val.bits();

        // Set user stack pointer (x2) and frame pointer
        tc.x[2] = ustack_top;
        tc.x[8] = ustack_top; // s0/fp = stack top

        tc
    }

    /// Get the program counter from the trap context
    pub fn sepc(&self) -> usize {
        self.sepc
    }

    /// Set the return program counter
    pub fn set_sepc(&mut self, sepc: usize) {
        self.sepc = sepc;
    }

    /// Get the current stack pointer
    pub fn sp(&self) -> usize {
        self.x[2]
    }

    /// Get/set a general-purpose register
    pub fn x(&self, index: usize) -> usize {
        self.x[index]
    }

    /// Get mutable reference to a general-purpose register
    pub fn x_mut(&mut self, index: usize) -> &mut usize {
        &mut self.x[index]
    }
}
