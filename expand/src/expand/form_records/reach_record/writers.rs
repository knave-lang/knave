use rustc_hash::FxHashMap;

use crate::core::ModuleId;
use crate::expand::budget_arena::BudgetId;
use crate::expand::form_records::definition_reach::ReachNode;
use crate::source::Span;

#[derive(Default)]
pub(super) struct Writers {
    writers: FxHashMap<BudgetId, Writer>,
}

#[derive(Clone, Copy)]
pub(super) enum Writer {
    Form(Span),
    Library(ModuleId, Span),
}

impl Writers {
    pub(super) fn add(&mut self, budget: BudgetId, writer: Writer) {
        self.writers.insert(budget, writer);
    }

    pub(super) fn of(&self, budget: BudgetId) -> Option<Writer> {
        self.writers.get(&budget).copied()
    }

    pub(super) fn is_watched_form(&self, budget: BudgetId) -> bool {
        matches!(self.writers.get(&budget), Some(Writer::Form(_)))
    }

    pub(super) fn node(&self, budget: BudgetId) -> Option<ReachNode> {
        match self.writers.get(&budget)? {
            Writer::Form(form) => Some(ReachNode::Form(*form)),
            Writer::Library(module, _) => Some(ReachNode::Library(*module)),
        }
    }

    pub(super) fn form(&self, budget: BudgetId) -> Option<Span> {
        match self.writers.get(&budget)? {
            Writer::Form(form) | Writer::Library(_, form) => Some(*form),
        }
    }
}
