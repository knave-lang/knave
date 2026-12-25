use super::stored_definitions::StoredDefinitions;
use super::undivided_values::UndividedValues;
use crate::types::owners::MovingOwners;

pub(super) struct MoveRules<'a> {
    pub(super) stored_definitions: StoredDefinitions,
    pub(super) undivided: UndividedValues<'a>,
    pub(super) moving_owners: &'a MovingOwners<'a>,
}
