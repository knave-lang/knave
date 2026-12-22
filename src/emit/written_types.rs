use super::fragment::{Code, Precedence};
use super::generic_callees::GenericCallees;
use super::open_literals::OpenLiterals;
use super::planned_program::PlannedProgram;
use super::shared_functions::SharedFunctions;
use crate::types::{TypedBinder, TypedDefinition, TypedExpr};

#[derive(Default)]
pub(super) struct WrittenTypes<'a> {
    literals: OpenLiterals,
    functions: SharedFunctions<'a>,
}

impl<'a> WrittenTypes<'a> {
    pub(super) fn of(
        planned: PlannedProgram<'a>,
        callees: &GenericCallees<'a>,
        definition: &'a TypedDefinition,
    ) -> Self {
        Self {
            literals: OpenLiterals::of(planned.program, callees, &definition.value),
            functions: SharedFunctions::of(planned, definition),
        }
    }

    pub(super) fn leaves_open(&self, literal: &TypedExpr) -> bool {
        self.literals.contains(literal)
    }

    pub(super) fn annotated(&self, binder: TypedBinder) -> TypedBinder {
        self.functions.annotated(binder)
    }

    pub(super) fn typed(&self, code: Code, value: &TypedExpr, ty: impl FnOnce() -> String) -> Code {
        if self.functions.needs_type(value) {
            Self::cast(code, &ty())
        } else {
            code
        }
    }

    pub(super) fn cast(value: Code, ty: &str) -> Code {
        let value = match value.precedence {
            Precedence::Atom | Precedence::Prefix => value,
            Precedence::Operator | Precedence::Block => value.parenthesized(),
        };
        Code::joined_outside_delimiters(
            vec![value, Code::atom(format!(" as {ty}"))],
            Precedence::Operator,
        )
    }
}
