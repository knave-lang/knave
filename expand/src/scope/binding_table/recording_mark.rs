use super::BindingTable;
use crate::scope::use_recording::TableUses;

pub(crate) struct RecordingMark {
    uses: TableUses,
}

impl RecordingMark {
    pub(crate) fn of(table: &BindingTable) -> Self {
        Self {
            uses: table.uses.clone(),
        }
    }

    pub(crate) fn restore(self, table: &mut BindingTable) {
        table.uses = self.uses;
    }
}
