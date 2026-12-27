use crate::types::{
    TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedPattern, TypedProgram,
};

pub(super) struct GivenFunction<'a> {
    program: &'a TypedProgram,
}

impl<'a> GivenFunction<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn after_statements<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let given = self.tail(value)?;
        self.after_statements(given)
            .or_else(|| self.takes_its_type_from_the_call(given).then_some(given))
    }

    fn tail<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => block.tail(),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                TypedPattern::sole_sure_arm(matched, self.program)?
                    .body
                    .tail()
            }
            _ => None,
        }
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
