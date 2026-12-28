use rustc_hash::FxHashSet;

use super::stored_definitions::StoredDefinitions;
use super::undivided_values::UndividedValues;
use crate::core::BindingId;
use crate::types::TypedProgram;
use crate::types::owners::MovingOwners;

pub(super) struct MoveRules<'a> {
    pub(super) program: &'a TypedProgram,
    pub(super) stored_definitions: StoredDefinitions,
    pub(super) undivided: UndividedValues<'a>,
    pub(super) moving_owners: &'a MovingOwners<'a>,
}

impl<'a> MoveRules<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        destroyed: &'a FxHashSet<BindingId>,
        moving_owners: &'a MovingOwners<'a>,
    ) -> Self {
        Self {
            program,
            stored_definitions: StoredDefinitions::of(program),
            undivided: UndividedValues::new(program.declarations.types(), destroyed),
            moving_owners,
        }
    }
}
