use std::rc::Rc;

use crate::core::{BindingId, ModuleId};
use crate::expand::budget_arena::BudgetId;
use crate::source::SourceId;

#[derive(Default)]
pub(super) struct ImportRecord {
    names: Vec<ImportedName>,
    failed: Vec<BudgetId>,
    unread: Vec<SourceId>,
}

pub(in crate::expand) struct ImportedName {
    pub(in crate::expand) module: ModuleId,
    pub(in crate::expand) name: Rc<str>,
    pub(in crate::expand) binding: BindingId,
}

impl ImportRecord {
    pub(super) fn import(&mut self, name: ImportedName) {
        self.names.push(name);
    }

    pub(super) fn names(&self) -> &[ImportedName] {
        &self.names
    }

    pub(super) fn fail(&mut self, importer: BudgetId) {
        self.failed.push(importer);
    }

    pub(super) fn failed(&self) -> &[BudgetId] {
        &self.failed
    }

    pub(super) fn leave_unread(&mut self, source: SourceId) {
        self.unread.push(source);
    }

    pub(super) fn unread(&self) -> &[SourceId] {
        &self.unread
    }
}
