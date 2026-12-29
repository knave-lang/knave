use std::rc::Rc;

use super::BudgetLink;
use super::written_names::WrittenNames;
use crate::expand::budget_arena::BudgetId;

#[derive(Default)]
pub(super) struct FailureRecord {
    failed: Vec<(BudgetId, WrittenNames)>,
    sought: Vec<(BudgetId, Rc<str>)>,
}

impl FailureRecord {
    pub(super) fn write(&mut self, form: BudgetId, names: WrittenNames) {
        self.failed.push((form, names));
    }

    pub(super) fn seek(&mut self, name: &str, user: BudgetId) {
        self.sought.push((user, name.into()));
    }

    pub(super) fn links(&self) -> impl Iterator<Item = BudgetLink> {
        self.sought.iter().flat_map(|(user, name)| {
            let givers = self.failed.iter().filter(|(_, names)| names.give(name));
            BudgetLink::to_each(*user, givers.map(|(giver, _)| *giver))
        })
    }
}
