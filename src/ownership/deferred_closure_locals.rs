use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::definitions::LocalDefinitions;
use super::moved_use::{PlaceUse, ValueUser};
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{FieldPlace, TypedAssignment, TypedLambda, WholeWrite};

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

    pub(super) fn refilled_place<'a>(
        &self,
        assignment: &'a TypedAssignment,
    ) -> Option<FieldPlace<'a>> {
        let place = WholeWrite::of(assignment)?.replaced_place()?;
        self.owns(place.root).then_some(place)
    }

    pub(super) fn use_of<'u>(&self, place: &'u FieldPlace<'u>, span: Span) -> PlaceUse<'u> {
        let user = match self.innermost {
            Some(_) => ValueUser::Closure,
            None => ValueUser::Function,
        };
        PlaceUse { place, span, user }
    }

    pub(super) fn owns(&self, local: BindingId) -> bool {
        (self.innermost.as_ref()).is_none_or(|own| own.contains(&local))
    }
}
