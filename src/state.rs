use std::sync::atomic::{AtomicUsize, Ordering};

/// The least significant bit signifies a closed channel.
const CLOSED: usize = 0b01;

// Using 2 as the step size preserves the `CLOSED_BIT`.
const VERSION_STEP: usize = 0b10;

/// The version part of the state. The lowest bit is always zero.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Version(usize);

/// Snapshot of the state. The first bit is used as the CLOSED bit.
/// The remaining bits are used as the version.
///
/// The CLOSED bit tracks whether all senders have been dropped. Dropping all
/// receivers does not set it.
#[derive(Copy, Clone, Debug)]
pub struct StateSnapshot(usize);

/// The state stored in an atomic integer.
///
/// The `Sender` uses `Release` ordering for storing a new state
/// and the `Receiver`s use `Acquire` ordering for loading the
/// current state. This ensures that written values are seen by
/// the `Receiver`s for a proper handover.
#[derive(Debug)]
pub struct AtomicState(AtomicUsize);

impl Version {
    /// Decrements the version.
    pub fn decrement(&mut self) {
        // Using a wrapping decrement here is required to ensure that the
        // operation is consistent with `std::sync::atomic::AtomicUsize::fetch_add()`
        // which wraps on overflow.
        self.0 = self.0.wrapping_sub(VERSION_STEP);
    }

    pub const INITIAL: Self = Version(0);
}

impl StateSnapshot {
    /// Extract the version from the state.
    pub fn version(self) -> Version {
        Version(self.0 & !CLOSED)
    }

    /// Is the closed bit set?
    pub fn is_closed(self) -> bool {
        (self.0 & CLOSED) == CLOSED
    }
}

impl AtomicState {
    /// Create a new `AtomicState` that is not closed and which has the
    /// version set to `Version::INITIAL`.
    pub fn new() -> Self {
        AtomicState(AtomicUsize::new(Version::INITIAL.0))
    }

    /// Load the current value of the state.
    ///
    /// Only used by the receiver and for debugging purposes.
    ///
    /// The receiver side (read-only) uses `Acquire` ordering for a proper handover
    /// of the shared value with the sender side (single writer). The state is always
    /// updated after modifying and before releasing the (exclusive) lock on the
    /// shared value.
    pub fn load(&self) -> StateSnapshot {
        StateSnapshot(self.0.load(Ordering::Acquire))
    }

    /// Increment the version counter.
    pub fn increment_version_while_locked(&self) {
        // Use `Release` ordering to ensure that the shared value
        // has been written before updating the version. The shared
        // value is still protected by an exclusive lock during this
        // method.
        self.0.fetch_add(VERSION_STEP, Ordering::Release);
    }

    /// Set the closed bit in the state.
    pub fn set_closed(&self) {
        self.0.fetch_or(CLOSED, Ordering::Release);
    }
}
