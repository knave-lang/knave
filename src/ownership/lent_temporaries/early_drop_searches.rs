use std::cell::RefCell;

use rustc_hash::FxHashSet;

use super::argument_walk::ArgumentWalk;
use super::drop_scope::DropScope;
use super::lenders::Lenders;
use super::local_owners::LocalOwners;
use super::reached_value::ReachedValue;
use super::settled_questions::SettledQuestions;
use crate::ownership::bound_locals::BoundLocals;
use crate::ownership::owned_parameters::OwnedParameters;
use crate::ownership::result_source::ResultSource;
use crate::types::TypedExpr;

pub(super) struct EarlyDropSearches<'w, 'p> {
    lenders: &'w Lenders<'p>,
    searched: RefCell<FxHashSet<*const TypedExpr>>,
}

impl<'w, 'p> EarlyDropSearches<'w, 'p> {
    pub(super) fn new(lenders: &'w Lenders<'p>) -> Self {
        Self {
            lenders,
            searched: RefCell::default(),
        }
    }

    pub(super) fn first_search_of<'e>(&self, call: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let is_first = (self.searched.borrow_mut()).insert(std::ptr::from_ref(call));
        is_first.then(|| self.dropped_by(call)).flatten()
    }

    fn dropped_by<'e>(&self, call: &'e TypedExpr) -> Option<ReachedValue<'e>> {
        let sources = self.lenders.sources.dropped_early(call);
        if sources.is_empty() {
            return None;
        }
        self.first_among(sources, call)
    }

    fn first_among<'e>(
        &self,
        sources: Vec<ResultSource<'e>>,
        call: &'e TypedExpr,
    ) -> Option<ReachedValue<'e>> {
        let in_the_call = BoundLocals::in_value(call, self.lenders.parts);
        let owned_parameters = OwnedParameters::default();
        let locals = (&in_the_call, &in_the_call);
        let owners = LocalOwners::of_a_call(self.lenders, &owned_parameters, locals);
        ArgumentWalk::new(
            owners,
            DropScope::Call,
            (self, &SettledQuestions::default()),
        )
        .first_temporary(sources)
    }
}
