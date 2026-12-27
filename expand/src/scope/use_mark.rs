use std::cell::Cell;

use super::use_recording::UseRecording;

#[derive(Clone, Default)]
pub(super) struct UseMark {
    used: Cell<bool>,
}

impl UseMark {
    pub(super) fn mark(&self, recording: UseRecording) {
        if recording == UseRecording::Recorded {
            self.used.set(true);
        }
    }

    pub(super) fn is_marked(&self) -> bool {
        self.used.get()
    }
}
