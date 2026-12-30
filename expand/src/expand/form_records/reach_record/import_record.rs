use std::rc::Rc;

use crate::core::{BindingId, ModuleId};
use crate::expand::budget_arena::BudgetId;
use crate::source::SourceId;

#[derive(Default)]
pub(super) struct ImportRecord {
    modules: Vec<(BudgetId, ModuleId)>,
    names: Vec<ImportedName>,
    failed: Vec<BudgetId>,
    unread: Vec<SourceId>,
}

pub(in crate::expand) enum Imported {
    Module(ModuleId),
    Name(ImportedName),
    UnknownNames,
    UnreadSource(SourceId),
}

pub(in crate::expand) struct ImportedName {
    pub(in crate::expand) module: ModuleId,
    pub(in crate::expand) name: Rc<str>,
    pub(in crate::expand) binding: BindingId,
}

impl ImportRecord {
    pub(super) fn note(&mut self, imported: Imported, importer: BudgetId) {
        match imported {
            Imported::Module(module) => self.modules.push((importer, module)),
            Imported::Name(name) => self.names.push(name),
            Imported::UnknownNames => self.failed.push(importer),
            Imported::UnreadSource(source) => self.unread.push(source),
        }
    }

    pub(super) fn modules(&self) -> &[(BudgetId, ModuleId)] {
        &self.modules
    }

    pub(super) fn names(&self) -> &[ImportedName] {
        &self.names
    }

    pub(super) fn failed(&self) -> &[BudgetId] {
        &self.failed
    }

    pub(super) fn unread(&self) -> &[SourceId] {
        &self.unread
    }
}
