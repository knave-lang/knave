use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::definitions::LocalDefinitions;
use crate::core::BindingId;
use crate::types::{FieldPlace, TypedAssignment, TypedLambda, WholeWrite};

#[derive(Clone, Default)]
pub(super) struct ClosureLocals(Option<Rc<FxHashSet<BindingId>>>);

impl ClosureLocals {
    pub(super) fn refilled_place<'a>(
        &self,
        assignment: &'a TypedAssignment,
    ) -> Option<FieldPlace<'a>> {
        let place = WholeWrite::of(assignment)?.replaced_place()?;
        self.owns(place.root).then_some(place)
    }

    fn owns(&self, local: BindingId) -> bool {
        self.0.as_ref().is_none_or(|own| own.contains(&local))
    }
}

#[derive(Default)]
pub(super) struct DeferredClosureLocals {
    definitions: LocalDefinitions,
    innermost: ClosureLocals,
}

impl DeferredClosureLocals {
    pub(super) fn enter(&mut self, lambda: &TypedLambda) -> ClosureLocals {
        let own = self.definitions.of(lambda);
        std::mem::replace(&mut self.innermost, ClosureLocals(Some(own)))
    }

    pub(super) fn leave(&mut self, enclosing: ClosureLocals) {
        self.innermost = enclosing;
    }

    pub(super) fn innermost(&self) -> ClosureLocals {
        self.innermost.clone()
    }

    pub(super) fn refilled_place<'a>(
        &self,
        assignment: &'a TypedAssignment,
    ) -> Option<FieldPlace<'a>> {
        self.innermost.refilled_place(assignment)
    }

    pub(super) fn owns(&self, local: BindingId) -> bool {
        self.innermost.owns(local)
    }
}
