use std::rc::Rc;

use super::BindingTable;
use crate::scope::use_recording::TableUses;
use crate::scope::use_recording::use_log::UseLog;

pub(crate) struct RecordedUses<'t> {
    table: &'t mut BindingTable,
}

impl<'t> RecordedUses<'t> {
    pub(crate) fn of(table: &'t mut BindingTable) -> Self {
        Self { table }
    }

    pub(crate) fn pause(self) {
        self.table.uses = TableUses::Ignored;
    }

    pub(crate) fn log_to(self, log: &Rc<UseLog>) {
        if matches!(self.table.uses, TableUses::Recorded) {
            self.table.uses = TableUses::Logged(Rc::clone(log));
        }
    }
}
