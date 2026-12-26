//! Set while an update installer is about to end the process.

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether this process is being handed over to the installer: set by
/// [`hand_over`], cleared by [`recover_from_failed_launch`] when the launch
/// fails. A type of its own so the tests can have one without touching the
/// app's.
pub struct HandOverFlag(AtomicBool);

impl HandOverFlag {
    pub const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    pub fn begin(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Ends a hand-over, and says whether one was under way: an install that
    /// failed before the hook (writing the installer out) took nothing away
    /// that would need giving back.
    pub fn end(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }

    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

impl Default for HandOverFlag {
    fn default() -> Self {
        Self::new()
    }
}

pub static HAND_OVER: HandOverFlag = HandOverFlag::new();

/// Whether the installer is about to end the process. The player starts no
/// track meanwhile (`Worker::start_current`): the hand-over begins with the
/// final reports, the window stays usable and media keys still reach the
/// player, and a track begun after them would be cut off a moment later, its
/// start reported to a server that never hears it stop.
pub fn handing_over() -> bool {
    HAND_OVER.is_set()
}
