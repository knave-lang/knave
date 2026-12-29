use super::argument_moves::ArgumentMoves;
use super::enclosing_definition::EnclosingDefinition;
use super::observable_effects::ObservableEffects;
use super::used_places::UsedPlaces;
use crate::ownership::changed_places::ChangedPlaces;
use crate::ownership::loans::LoanPlace;
use crate::types::{PassedCall, TypedArgument};

pub(super) struct ArgumentEffects<'a> {
    observable: ObservableEffects<'a>,
    moves: ArgumentMoves<'a>,
    arguments: &'a [TypedArgument],
}

impl<'a> ArgumentEffects<'a> {
    pub(super) fn of(enclosing: EnclosingDefinition<'a>, call: PassedCall<'a>) -> Self {
        Self {
            observable: ObservableEffects::new(enclosing.program),
            moves: ArgumentMoves::of(enclosing, call),
            arguments: call.arguments,
        }
    }

    pub(super) fn show_the_order_of(&self, earlier: usize, later: usize) -> bool {
        self.interfere(earlier, later) || self.happen_in_both(earlier, later)
    }

    pub(super) fn may_happen_in(&self, position: usize) -> bool {
        (self.observable).may_happen_in(&self.arguments[position].value)
    }

    pub(super) fn interfere(&self, earlier: usize, later: usize) -> bool {
        self.changes_or_moves_a_place_of(earlier, later)
            || self.changes_or_moves_a_place_of(later, earlier)
    }

    pub(super) fn move_a_place_of(&self, position: usize, used_by: usize) -> bool {
        self.moves.take_a_place_of(position, used_by)
    }

    fn changes_or_moves_a_place_of(&self, position: usize, used_by: usize) -> bool {
        let [value, user] = [position, used_by].map(|position| &self.arguments[position].value);
        ChangedPlaces::in_value(value)
            .filter_map(LoanPlace::of)
            .any(|changed| UsedPlaces::of(user).overlap(&changed))
            || self.move_a_place_of(position, used_by)
    }

    fn happen_in_both(&self, earlier: usize, later: usize) -> bool {
        self.may_happen_in(earlier) && self.may_happen_in(later)
    }
}
