use super::held_owners::HeldOwners;
use crate::core::BindingId;
use crate::types::owners::MovingOwners;
use crate::types::{TypedDefinition, TypedExpr, TypedProgram};

pub(in crate::ownership) struct StandingProblems<'p> {
    owners_of_replaced_reader: Option<HeldOwners<'p>>,
}

impl<'p> StandingProblems<'p> {
    pub(in crate::ownership) fn in_definition(
        program: &'p TypedProgram,
        definition: &'p TypedDefinition,
        owners: &MovingOwners,
    ) -> Self {
        let replaced = program.ownership.field_copies.checked().readers();
        Self {
            owners_of_replaced_reader: (replaced.contains(&definition.binding))
                .then(|| HeldOwners::in_function(program, definition, owners)),
        }
    }

    pub(in crate::ownership) fn include_use_of(&self, used: Option<BindingId>) -> bool {
        (self.owners_of_replaced_reader.as_ref())
            .is_none_or(|owners| used.is_some_and(|used| owners.are_in_binding(used)))
    }

    pub(in crate::ownership) fn include_pass_of(&self, closure: &'p TypedExpr) -> bool {
        (self.owners_of_replaced_reader.as_ref())
            .is_none_or(|owners| owners.are_in_closure(closure))
    }
}
