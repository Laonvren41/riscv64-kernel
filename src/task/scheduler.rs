//! Process scheduler
//!
//! Implements a round-robin scheduler with priority support.
//! Tasks are scheduled preemptively based on timer interrupts.

use crate::task::{Pid, ProcessState, PROCESS_MANAGER};
use alloc::collections::VecDeque;

/// Task scheduler
pub struct Scheduler {
    /// Run queue (FIFO for round-robin)
    ready_queue: VecDeque<Pid>,
    /// Current time slice counter
    ticks: usize,
}

impl Scheduler {
    /// Create a new scheduler with empty run queue
    pub fn new() -> Self {
        Self {
            ready_queue: VecDeque::new(),
            ticks: 0,
        }
    }

    /// Add a task to the run queue
    pub fn enqueue(&mut self, pid: Pid) {
        self.ready_queue.push_back(pid);
    }

    /// Remove a task from the run queue
    pub fn dequeue(&mut self, pid: Pid) {
        self.ready_queue.retain(|&p| p != pid);
    }

    /// Select the next task to run
    ///
    /// Returns the PID of the next runnable task,
    /// or None if no tasks are available.
    pub fn next_task(&mut self) -> Option<Pid> {
        // Try to get next ready task
        loop {
            if let Some(pid) = self.ready_queue.pop_front() {
                // Check if the task is still runnable
                let is_runnable = PROCESS_MANAGER
                    .lock()
                    .get_process(pid)
                    .map(|proc| {
                        let proc = proc.lock();
                        matches!(proc.state, ProcessState::Ready | ProcessState::Running)
                    })
                    .unwrap_or(false);

                if is_runnable {
                    // Re-enqueue at the back (round-robin)
                    self.ready_queue.push_back(pid);
                    return Some(pid);
                }
                // Task is no longer runnable - skip it
            } else {
                // Run queue is empty
                // In a real kernel, we'd run the idle task
                return None;
            }
        }
    }

    /// Get the number of tasks in the run queue
    pub fn task_count(&self) -> usize {
        self.ready_queue.len()
    }

    /// Check if the run queue is empty
    pub fn is_empty(&self) -> bool {
        self.ready_queue.is_empty()
    }
}
