use super::fragment::{Code, Precedence};
use super::generic_callees::GenericCallees;
use super::open_literals::OpenLiterals;
use super::shared_functions::SharedFunctions;
use crate::types::{TypedBinder, TypedExpr, TypedProgram};

#[derive(Default)]
pub(super) struct WrittenTypes<'a> {
    literals: OpenLiterals,
    functions: SharedFunctions<'a>,
}

impl<'a> WrittenTypes<'a> {
    pub(super) fn of(
        program: &'a TypedProgram,
        callees: &GenericCallees<'a>,
        definition: &'a TypedExpr,
    ) -> Self {
        Self {
            literals: OpenLiterals::of(program, callees, definition),
            functions: SharedFunctions::of(program, callees.plan(), definition),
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
