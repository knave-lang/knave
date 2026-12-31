use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::BudgetLink;
use crate::core::QualifiedName;
use crate::expand::budget_arena::BudgetId;

#[derive(Default)]
pub(super) struct CaseRecord {
    givers: FxHashMap<Rc<str>, Vec<BudgetId>>,
    matched: Vec<(BudgetId, Rc<str>)>,
}

impl CaseRecord {
    pub(super) fn give(&mut self, case: &Rc<str>, giver: BudgetId) {
        self.givers.entry(Rc::clone(case)).or_default().push(giver);
    }

    pub(super) fn match_name(&mut self, name: Rc<str>, user: BudgetId) {
        self.matched.push((user, name));
    }

    pub(super) fn links(&self) -> impl Iterator<Item = BudgetLink> {
        self.matched.iter().flat_map(|(user, name)| {
            let givers = self.givers.get(Self::case_in(name)).into_iter().flatten();
            BudgetLink::to_each(*user, givers.copied())
        })
    }

    fn case_in(name: &str) -> &str {
        QualifiedName::new(name).last_segment().unwrap_or(name)
    }
}
