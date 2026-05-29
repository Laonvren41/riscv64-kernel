//! Signal handling
//!
//! Implements POSIX-style signal delivery and handling.

use crate::task::Pid;

/// Signal numbers
pub const SIGINT: usize = 2;
pub const SIGQUIT: usize = 3;
pub const SIGILL: usize = 4;
pub const SIGABRT: usize = 6;
pub const SIGKILL: usize = 9;
pub const SIGSEGV: usize = 11;
pub const SIGPIPE: usize = 13;
pub const SIGTERM: usize = 15;
pub const SIGCHLD: usize = 17;
pub const SIGUSR1: usize = 10;
pub const SIGUSR2: usize = 12;

/// Default signal actions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalAction {
    /// Terminate the process
    Terminate,
    /// Ignore the signal
    Ignore,
    /// Stop the process
    Stop,
    /// Continue a stopped process
    Continue,
}

/// Get the default action for a signal
pub fn default_action(signum: usize) -> SignalAction {
    match signum {
        SIGKILL | SIGTERM | SIGINT | SIGQUIT | SIGILL | SIGABRT | SIGSEGV => {
            SignalAction::Terminate
        }
        SIGCHLD => SignalAction::Ignore,
        _ => SignalAction::Terminate,
    }
}

/// Signal set (bitmask, max 32 signals)
#[derive(Debug, Clone, Copy, Default)]
pub struct SignalSet(pub u32);

impl SignalSet {
    pub fn new() -> Self {
        Self(0)
    }

    pub fn add(&mut self, signum: usize) {
        if signum < 32 {
            self.0 |= 1 << signum;
        }
    }

    pub fn remove(&mut self, signum: usize) {
        if signum < 32 {
            self.0 &= !(1 << signum);
        }
    }

    pub fn contains(&self, signum: usize) -> bool {
        signum < 32 && (self.0 & (1 << signum)) != 0
    }

    pub fn is_empty(&self) -> bool {
        self.0 == 0
    }
}
