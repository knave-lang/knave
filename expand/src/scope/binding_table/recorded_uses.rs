use super::BindingTable;
use crate::scope::use_recording::UseRecording;

pub(crate) struct RecordedUses<'t> {
    table: &'t mut BindingTable,
}

impl<'t> RecordedUses<'t> {
    pub(crate) fn of(table: &'t mut BindingTable) -> Self {
        Self { table }
    }

    pub(crate) fn pause(self) {
        self.table.uses = UseRecording::Ignored;
    }

    pub(crate) fn resume(self) {
        self.table.uses = UseRecording::Recorded;
    }
}
