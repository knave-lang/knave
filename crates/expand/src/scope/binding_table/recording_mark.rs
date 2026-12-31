use super::BindingTable;
use crate::scope::use_recording::UseRecording;

pub(crate) struct RecordingMark {
    uses: UseRecording,
}

impl RecordingMark {
    pub(crate) fn of(table: &BindingTable) -> Self {
        Self { uses: table.uses }
    }

    pub(crate) fn restore(self, table: &mut BindingTable) {
        table.uses = self.uses;
    }
}
