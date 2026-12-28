use super::loan_slots::WantedSlots;
use crate::types::{
    Borrow, ExtraLayers, PositionTie, SingleInstantiations, Type, TypedArgument, TypedExpr,
    TypedProgram,
};

pub struct ResultSource<'e> {
    tie: PositionTie,
    argument: &'e TypedExpr,
    wanted: WantedSlots,
}

pub struct KeptArgument<'e, 't> {
    argument: &'e TypedArgument,
    parameter: Option<&'t Type>,
    wanted: WantedSlots,
}

impl<'e> ResultSource<'e> {
    pub fn kept_by_closure(
        parameter: &Type,
        argument: &'e TypedArgument,
        instantiations: &SingleInstantiations,
    ) -> Self {
        let tie = if parameter.is_reference() {
            PositionTie::Lent
        } else {
            PositionTie::Held
        };
        let settled = (instantiations.settle_references_of(parameter)).then_some(parameter);
        let layers_copied_through = ExtraLayers::of(argument, settled).count();
        Self {
            tie,
            argument: &argument.value,
            wanted: WantedSlots::all().behind_references(layers_copied_through),
        }
    }

    pub fn kept_by_call(
        tie: PositionTie,
        kept: KeptArgument<'e, '_>,
        program: &TypedProgram,
    ) -> Self {
        let value = &kept.argument.value;
        let lends_itself = !program.type_holds_borrow(value.ty.referent());
        let tie = match tie {
            PositionTie::Lent if !lends_itself => PositionTie::Held,
            tie => tie,
        };
        Self {
            wanted: kept.wanted_under(tie),
            tie,
            argument: value,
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

impl<'e, 't> KeptArgument<'e, 't> {
    pub fn new(
        argument: &'e TypedArgument,
        parameter: Option<&'t Type>,
        wanted: WantedSlots,
    ) -> Self {
        Self {
            argument,
            parameter,
            wanted,
        }
    }

    fn wanted_under(&self, tie: PositionTie) -> WantedSlots {
        match self.argument.borrow {
            Borrow::Shared | Borrow::Mutable if tie != PositionTie::Lent => {
                self.wanted.of_the_referent()
            }
            _ => {
                let layers = ExtraLayers::of(self.argument, self.parameter).count();
                self.wanted.behind_references(layers)
            }
        }
    }
}
