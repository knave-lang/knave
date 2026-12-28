use super::preceded_function::PrecededFunction;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub(super) struct GivenFunction<'a> {
    program: &'a TypedProgram,
}

impl<'a> GivenFunction<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn after_statements<'e>(
        &self,
        value: &'e TypedExpr,
    ) -> Option<PrecededFunction<'e>> {
        (self.preceded(value)).filter(|preceded| !preceded.uses_a_local_of_its_statements())
    }

    pub(super) fn uses_a_local_of_its_statements(&self, value: &TypedExpr) -> bool {
        (self.preceded(value)).is_some_and(|preceded| preceded.uses_a_local_of_its_statements())
    }

    fn preceded<'e>(&self, value: &'e TypedExpr) -> Option<PrecededFunction<'e>> {
        let preceded = PrecededFunction::at_the_tail(value, self.program);
        (preceded.follows_statements() && self.takes_its_type_from_the_call(preceded.function()))
            .then_some(preceded)
    }

    pub(super) fn takes_its_type_from_the_call(&self, value: &TypedExpr) -> bool {
        self.program.is_function_returning_borrow(&value.ty)
            && match &value.kind {
                TypedExprKind::Fn(lambda) => Self::uses_a_parameter(lambda),
                _ => self.program.template_borrows.is_template(value),
            }
    }

    fn uses_a_parameter(lambda: &TypedLambda) -> bool {
        (lambda.params.iter())
            .any(|param| (lambda.body.expressions()).any(|expr| expr.mentions_local(param.binding)))
    }
}
