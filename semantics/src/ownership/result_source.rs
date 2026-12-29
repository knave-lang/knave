use super::loan_slots::{CoercedReferences, WantedSlots};
use crate::types::{
    Borrow, ExtraLayers, PositionTie, Type, TypedArgument, TypedExpr, TypedExprKind, TypedProgram,
};

pub struct ResultSource<'e> {
    tie: PositionTie,
    lives_with_its_result: bool,
    argument: &'e TypedExpr,
    coerced_references: CoercedReferences,
    wanted: WantedSlots,
}

pub struct KeptArgument<'e, 't> {
    argument: &'e TypedArgument,
    parameter: Option<&'t Type>,
    wanted: WantedSlots,
    coercion: Coercion,
}

#[derive(Clone, Copy)]
enum Coercion {
    ByRust,
    Written,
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
            lives_with_its_result: false,
            argument: &argument.value,
            coerced_references: Self::left_to_coerce(argument.borrow, references_copied_through),
            wanted: CoercedReferences::from(references_copied_through).behind(&WantedSlots::all()),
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
        let lives_with_its_result =
            tie == PositionTie::Lent && kept.wanted_under(tie).name_the_reference_alone();
        let tie = match tie {
            PositionTie::Lent if !lends_itself => PositionTie::Held,
            tie => tie,
        };
        Self {
            wanted: kept.wanted_under(tie),
            tie,
            lives_with_its_result,
            argument: value,
            coerced_references: match kept.coercion {
                Coercion::ByRust => Self::left_to_coerce(kept.argument.borrow, kept.extra_layers()),
                Coercion::Written => CoercedReferences::NONE,
            },
        }
    }

    fn left_to_coerce(borrow: Borrow, references: usize) -> CoercedReferences {
        CoercedReferences::from(match borrow {
            Borrow::Deref(written) => references.saturating_sub(written),
            _ => references,
        })
    }

    pub fn wanted(&self) -> &WantedSlots {
        &self.wanted
    }

    pub fn lives_with_its_result(&self) -> bool {
        self.lives_with_its_result
    }

    pub fn tie(&self) -> PositionTie {
        self.tie
    }

    pub fn coerced_references(&self) -> CoercedReferences {
        self.coerced_references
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
            coercion: Coercion::ByRust,
        }
    }

    pub fn written_in_a_template(self) -> Self {
        Self {
            coercion: Coercion::Written,
            ..self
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
            _ => CoercedReferences::from(self.extra_layers()).behind(&self.wanted),
        }
    }

    fn extra_layers(&self) -> usize {
        match self.argument.borrow {
            Borrow::Passthrough => self.layers_above_the_innermost_reference(),
            _ => ExtraLayers::of(self.argument, self.parameter).count(),
        }
    }

    fn layers_above_the_innermost_reference(&self) -> usize {
        let written = self.parameter.map_or(0, Type::depth_of_references_and_muts);
        let passed = self.argument.value.ty.depth_of_references_and_muts();
        passed.saturating_sub(written.max(1))
    }
}
