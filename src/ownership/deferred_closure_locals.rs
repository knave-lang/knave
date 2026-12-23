use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::definitions::LocalDefinitions;
use crate::core::BindingId;
use crate::types::{TypedAssignment, TypedLambda, WholeWrite};

pub(super) struct EnclosingLocals(Option<Rc<FxHashSet<BindingId>>>);

#[derive(Default)]
pub(super) struct DeferredClosureLocals {
    definitions: LocalDefinitions,
    innermost: Option<Rc<FxHashSet<BindingId>>>,
}

impl DeferredClosureLocals {
    pub(super) fn enter(&mut self, lambda: &TypedLambda) -> EnclosingLocals {
        let own = self.definitions.of(lambda);
        EnclosingLocals(self.innermost.replace(own))
    }

    pub(super) fn leave(&mut self, enclosing: EnclosingLocals) {
        self.innermost = enclosing.0;
    }

    pub(super) fn refilled_local(&self, assignment: &TypedAssignment) -> Option<BindingId> {
        let local = WholeWrite::of(assignment)?.replaced_local()?;
        self.owns(local).then_some(local)
    }

    pub(super) fn owns(&self, local: BindingId) -> bool {
        (self.innermost.as_ref()).is_none_or(|own| own.contains(&local))
    }
}
