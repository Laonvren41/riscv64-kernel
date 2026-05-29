//! Context switch implementation
//!
//! Performs the actual CPU context switch between tasks.

use crate::arch::riscv::context::TaskContext;
use crate::task::{PROCESS_MANAGER, Pid};

/// Switch to a new task by PID
///
/// Saves the current task's context and restores the target task's context.
/// This is called by the scheduler.
pub fn switch_to(pid: Pid) {
    // TODO: Implement proper context switch
    // This would save the current context and restore the target's context
    // using the __switch assembly routine
    info!("[switch] Switching to process {}", pid);
    PROCESS_MANAGER.lock().current_pid = pid;
}

extern "C" {
    /// Assembly context switch routine
    /// fn __switch(from: &mut TaskContext, to: &TaskContext)
    pub fn __switch(from: *mut TaskContext, to: *const TaskContext);
}
