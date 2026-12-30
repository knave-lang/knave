use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::BudgetLink;
use super::given_names::ClaimedNames;
use crate::core::QualifiedName;
use crate::expand::budget_arena::BudgetId;

#[derive(Default)]
pub(super) struct FailureRecord {
    givers: FxHashMap<Rc<str>, Vec<BudgetId>>,
    guessers: FxHashMap<Rc<str>, Vec<BudgetId>>,
    sought: Vec<(BudgetId, Rc<str>)>,
}

impl FailureRecord {
    pub(super) fn claim(&mut self, form: BudgetId, names: ClaimedNames) {
        match names {
            ClaimedNames::Known(names) => self.give(form, names.into_all()),
            ClaimedNames::Guessed(names) => self.guess(form, names),
        }
    }

    fn guess(&mut self, form: BudgetId, names: Vec<Rc<str>>) {
        for name in &names {
            let guessers = self.guessers.entry(Rc::clone(name)).or_default();
            guessers.push(form);
        }
        self.give(form, names);
    }

    fn give(&mut self, form: BudgetId, names: impl IntoIterator<Item = Rc<str>>) {
        for name in names {
            self.givers.entry(name).or_default().push(form);
        }
    }

    pub(super) fn seek(&mut self, name: &str, user: BudgetId) {
        self.sought.push((user, name.into()));
    }

    pub(super) fn givers_of(&self, name: &str) -> impl Iterator<Item = BudgetId> {
        self.givers.get(name).into_iter().flatten().copied()
    }

    pub(super) fn guessers_of(&self, name: &str) -> impl Iterator<Item = BudgetId> {
        self.guessers.get(name).into_iter().flatten().copied()
    }

    pub(super) fn links(&self) -> impl Iterator<Item = BudgetLink> {
        self.sought.iter().flat_map(|(user, name)| {
            let owner = QualifiedName::new(name).owner();
            let givers = [Some(&**name), owner].into_iter().flatten();
            BudgetLink::to_each(*user, givers.flat_map(|name| self.givers_of(name)))
        })
    }
}
