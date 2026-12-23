use rustc_hash::FxHashMap;

use super::open_number::OpenNumber;
use super::open_numbers::OpenNumbers;
use crate::core::BindingId;
use crate::types::admissible::Admissible;
use crate::types::admissible_types::AdmissibleTypes;
use crate::types::open_literals::OpenProgram;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct OpenBody<'a> {
    definition: &'a TypedDefinition,
    program: OpenProgram<'a>,
    decided: &'a FxHashMap<GenericId, Type>,
}

impl<'a> OpenBody<'a> {
    pub(in crate::types) fn new(
        definition: &'a TypedDefinition,
        program: OpenProgram<'a>,
        decided: &'a FxHashMap<GenericId, Type>,
    ) -> Self {
        Self {
            definition,
            program,
            decided,
        }
    }

    pub(in crate::types) fn accepts(&self, admissible: &AdmissibleTypes<'_>) -> bool {
        let type_texts = &self.program.typed().type_texts;
        (type_texts.value_and_operands_of(self.definition))
            .all(|expr| self.accepts_in(expr, admissible))
    }

    fn accepts_in(&self, expr: &TypedExpr, admissible: &AdmissibleTypes<'_>) -> bool {
        let numbers_fit = OpenNumbers::held_by(expr)
            .without(self.decided)
            .fit_a_type_parameter(|number| {
                Self::fits_every_type(number, &admissible.of(number.generic()))
            });
        numbers_fit
            && self.keeps_literal(expr)
            && (expr.children().into_iter()).all(|child| self.accepts_in(child, admissible))
    }

    fn keeps_literal(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                *function == self.definition.binding || !self.passes_literal_on(*function, &expr.ty)
            }
            _ => true,
        }
    }

    fn passes_literal_on(&self, function: BindingId, actual: &Type) -> bool {
        let actual = actual.substitute(self.decided);
        (self.program.uses_of(function))
            .is_some_and(|entry| entry.target().gives_literal_a_type_parameter(&actual))
    }

    fn fits_every_type(number: OpenNumber<'_>, admissible: &Admissible) -> bool {
        match admissible {
            Admissible::Unbounded => false,
            Admissible::Open(types) | Admissible::Closed(types) => {
                types.iter().all(|ty| number.fits(ty))
            }
        }
    }
}
