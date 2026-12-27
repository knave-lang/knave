use super::definitions::{DefinitionRange, DefinitionRanges};
use crate::core::BindingId;
use crate::types::{FieldPlace, TypedAssignment, TypedLambda, WholeWrite};

pub(super) struct EnclosingLocals(Option<DefinitionRange>);

#[derive(Default)]
pub(super) struct DeferredClosureLocals {
    definitions: DefinitionRanges,
    innermost: Option<DefinitionRange>,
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

    pub(super) fn owns(&self, local: BindingId) -> bool {
        (self.innermost.as_ref()).is_none_or(|own| own.contains(local))
    }
}
