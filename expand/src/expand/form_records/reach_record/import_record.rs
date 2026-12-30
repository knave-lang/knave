use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::expand::budget_arena::BudgetId;
use crate::source::SourceId;

#[derive(Default)]
pub(super) struct ImportRecord {
    definers: FxHashMap<BindingId, BudgetId>,
    imported: Vec<BindingId>,
    failed: Vec<BudgetId>,
    unread: Vec<SourceId>,
}

impl ImportRecord {
    pub(super) fn define(&mut self, binding: BindingId, definer: BudgetId) {
        self.definers.insert(binding, definer);
    }

    pub(super) fn import(&mut self, binding: BindingId) {
        self.imported.push(binding);
    }

    pub(super) fn fail(&mut self, importer: BudgetId) {
        self.failed.push(importer);
    }

    pub(super) fn leave_unread(&mut self, source: SourceId) {
        self.unread.push(source);
    }

    pub(super) fn unread(&self) -> &[SourceId] {
        &self.unread
    }

    pub(super) fn failed_or_defining_an_import(&self) -> impl Iterator<Item = BudgetId> {
        let defining = self.imported.iter();
        let defining = defining.filter_map(|binding| self.definers.get(binding));
        self.failed.iter().chain(defining).copied()
    }
}
