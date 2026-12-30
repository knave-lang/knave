use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::BudgetLink;
use super::written_names::WrittenNames;
use crate::core::QualifiedName;
use crate::expand::budget_arena::BudgetId;

#[derive(Default)]
pub(super) struct FailureRecord {
    givers: FxHashMap<Rc<str>, Vec<BudgetId>>,
    sought: Vec<(BudgetId, Rc<str>)>,
}

impl FailureRecord {
    pub(super) fn write(&mut self, form: BudgetId, names: WrittenNames) {
        for name in names.into_all() {
            self.givers.entry(name).or_default().push(form);
        }
    }

    pub(super) fn seek(&mut self, name: &str, user: BudgetId) {
        self.sought.push((user, name.into()));
    }

    pub(super) fn givers_of(&self, name: &str) -> impl Iterator<Item = BudgetId> {
        self.givers.get(name).into_iter().flatten().copied()
    }

    pub(super) fn links(&self) -> impl Iterator<Item = BudgetLink> {
        self.sought.iter().flat_map(|(user, name)| {
            let owner = QualifiedName::new(name).owner();
            let givers = [Some(&**name), owner].into_iter().flatten();
            BudgetLink::to_each(*user, givers.flat_map(|name| self.givers_of(name)))
        })
    }
}
