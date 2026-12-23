use super::loan_slots::WantedSlots;
use crate::types::{Borrow, PositionTie, Type, TypedArgument, TypedExpr, TypedProgram};

pub struct ResultSource<'e> {
    tie: PositionTie,
    argument: &'e TypedExpr,
    wanted: WantedSlots,
}

impl<'e> ResultSource<'e> {
    pub fn kept_by_closure(parameter: &Type, argument: &'e TypedExpr) -> Self {
        let tie = if parameter.is_reference() {
            PositionTie::Lent
        } else {
            PositionTie::Held
        };
        Self {
            tie,
            argument,
            wanted: WantedSlots::all(),
        }
    }

    pub fn kept_by_call(
        tie: PositionTie,
        (argument, wanted): (&'e TypedArgument, WantedSlots),
        program: &TypedProgram,
    ) -> Self {
        let value = &argument.value;
        let lends_itself = !program.type_holds_borrow(value.ty.referent());
        let tie = match tie {
            PositionTie::Lent if !lends_itself => PositionTie::Held,
            tie => tie,
        };
        Self {
            wanted: Self::wanted_of(tie, argument, wanted),
            tie,
            argument: value,
        }
    }

    fn wanted_of(tie: PositionTie, argument: &TypedArgument, passed: WantedSlots) -> WantedSlots {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable if tie != PositionTie::Lent => {
                passed.of_the_referent()
            }
            Borrow::Deref(references) => passed.behind_references(references),
            _ => {
                let collapsed = argument.layers_collapsed_onto_a_shared_reference();
                passed.behind_references(collapsed.unwrap_or_default())
            }
        }
    }

    pub fn wanted(&self) -> &WantedSlots {
        &self.wanted
    }

    pub fn tie(&self) -> PositionTie {
        self.tie
    }

    pub fn argument(&self) -> &'e TypedExpr {
        self.argument
    }
}
