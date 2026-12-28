use super::observable_effects::ObservableEffects;
use crate::ownership::ChangedLocals;
use crate::types::{TypedArgument, TypedProgram};

pub(super) struct ArgumentEffects<'a> {
    observable: ObservableEffects<'a>,
    arguments: &'a [TypedArgument],
}

impl<'a> ArgumentEffects<'a> {
    pub(super) fn of(program: &'a TypedProgram, arguments: &'a [TypedArgument]) -> Self {
        Self {
            observable: ObservableEffects::new(program),
            arguments,
        }
    }

    pub(super) fn show_the_order_of(&self, earlier: usize, later: usize) -> bool {
        self.interfere(earlier, later) || self.happen_in_both(earlier, later)
    }

    pub(super) fn may_happen_in(&self, position: usize) -> bool {
        (self.observable).may_happen_in(&self.arguments[position].value)
    }

    pub(super) fn interfere(&self, earlier: usize, later: usize) -> bool {
        let [earlier, later] = [earlier, later].map(|position| &self.arguments[position].value);
        ChangedLocals::in_value(earlier).are_mentioned_by(later)
            || ChangedLocals::in_value(later).are_mentioned_by(earlier)
    }

    fn happen_in_both(&self, earlier: usize, later: usize) -> bool {
        self.may_happen_in(earlier) && self.may_happen_in(later)
    }
}
