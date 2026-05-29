//! SBI (Supervisor Binary Interface) interface wrapper
//!
//! Provides safe abstractions over SBI calls used by the kernel.

use sbi_rt::{system_reset, NoReason, Shutdown, SbiRet};

/// Legacy console putchar - write a single character to debug console
pub fn console_putchar(c: u8) {
    #[allow(deprecated)]
    sbi_rt::legacy::console_putchar(c as usize);
}

/// Get the SBI specification version
pub fn get_sbi_version() -> usize {
    sbi_rt::get_spec_version()
}

/// Get the SBI implementation ID
pub fn get_sbi_impl_id() -> usize {
    sbi_rt::get_sbi_impl_id()
}

/// Set a timer for stime_value microseconds from now
pub fn set_timer(stime_value: u64) -> SbiRet {
    sbi_rt::set_timer(stime_value)
}

/// Shutdown the machine
pub fn shutdown(failure: bool) -> ! {
    if failure {
        system_reset(Shutdown, NoReason);
    } else {
        system_reset(Shutdown, NoReason);
    }
    unreachable!()
}
