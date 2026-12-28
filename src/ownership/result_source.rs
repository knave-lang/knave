use super::loan_slots::WantedSlots;
use crate::types::{
    Borrow, ExtraLayers, PositionTie, Type, TypedArgument, TypedExpr, TypedExprKind, TypedProgram,
};

pub struct ResultSource<'e> {
    tie: PositionTie,
    argument: &'e TypedExpr,
    borrow: Borrow,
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
        references_copied_through: usize,
    ) -> Self {
        let tie = if parameter.is_reference() {
            PositionTie::Lent
        } else {
            PositionTie::Held
        };
        Self {
            tie,
            argument: &argument.value,
            borrow: argument.borrow,
            wanted: WantedSlots::all().behind_references(references_copied_through),
        }
    }

    pub fn kept_by_call(
        tie: PositionTie,
        kept: KeptArgument<'e, '_>,
        program: &TypedProgram,
    ) -> Self {
        let value = &kept.argument.value;
        let lends_itself =
            !program.type_holds_borrow(value.ty.referent()) || kept.lends_a_whole_temporary();
        let tie = match tie {
            PositionTie::Lent if !lends_itself => PositionTie::Held,
            tie => tie,
        };
        Self {
            wanted: kept.wanted_under(tie),
            tie,
            argument: value,
            borrow: kept.argument.borrow,
        }
    }

    pub fn wanted(&self) -> &WantedSlots {
        &self.wanted
    }

    pub fn tie(&self) -> PositionTie {
        self.tie
    }

    pub fn copies_the_argument_out(&self) -> bool {
        matches!(self.borrow, Borrow::Deref(_))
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

    fn lends_a_whole_temporary(&self) -> bool {
        let lent = match &self.argument.value.kind {
            TypedExprKind::Borrow(_, value) => value,
            _ => &self.argument.value,
        };
        !lent.is_place()
            && self
                .wanted_under(PositionTie::Lent)
                .take_the_reference_and_all_beneath()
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
