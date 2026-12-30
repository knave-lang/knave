use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::BudgetLink;
use crate::core::{BindingId, QualifiedName};
use crate::expand::budget_arena::BudgetId;

#[derive(Default)]
pub(super) struct CaseRecord {
    givers: FxHashMap<Rc<str>, Vec<BudgetId>>,
    importers: Vec<BudgetId>,
    patterns: Vec<(BudgetId, MatchedName)>,
}

pub(in crate::expand) struct MatchedName {
    pub(in crate::expand) name: Rc<str>,
    pub(in crate::expand) meaning: NameMeaning,
}

#[derive(Clone, Copy)]
pub(in crate::expand) enum NameMeaning {
    Binder(BindingId),
    Case,
    Unfound,
}

impl NameMeaning {
    pub(in crate::expand) fn of_binder(name: &str, binding: BindingId) -> Self {
        if QualifiedName::new(name).is_qualified() {
            Self::Unfound
        } else {
            Self::Binder(binding)
        }
    }
}

impl MatchedName {
    pub(super) fn binder(&self) -> Option<BindingId> {
        match self.meaning {
            NameMeaning::Binder(binding) => Some(binding),
            NameMeaning::Case | NameMeaning::Unfound => None,
        }
    }

    fn case(&self) -> &str {
        let name = QualifiedName::new(&self.name);
        name.last_segment().unwrap_or(&self.name)
    }
}

impl CaseRecord {
    pub(super) fn give(&mut self, case: &Rc<str>, giver: BudgetId) {
        self.givers.entry(Rc::clone(case)).or_default().push(giver);
    }

    pub(super) fn import(&mut self, importer: BudgetId) {
        self.importers.push(importer);
    }

    pub(super) fn importers(&self) -> &[BudgetId] {
        &self.importers
    }

    pub(super) fn match_name(&mut self, matched: MatchedName, user: BudgetId) {
        self.patterns.push((user, matched));
    }

    pub(super) fn patterns(&self) -> &[(BudgetId, MatchedName)] {
        &self.patterns
    }

    pub(super) fn links(&self) -> impl Iterator<Item = BudgetLink> {
        (self.patterns.iter()).flat_map(|(user, matched)| {
            let givers = self.givers.get(matched.case()).into_iter().flatten();
            let importers = self.importers_of(matched).iter();
            BudgetLink::to_each(*user, givers.chain(importers).copied())
        })
    }

    fn importers_of(&self, matched: &MatchedName) -> &[BudgetId] {
        match matched.meaning {
            NameMeaning::Unfound => &self.importers,
            NameMeaning::Binder(_) | NameMeaning::Case => &[],
        }
    }
}
