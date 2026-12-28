use super::loan_names::LoanNames;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::TypedLambda;

#[derive(Clone, Copy)]
pub struct Closure<'w> {
    lambda: &'w TypedLambda,
    span: Span,
}

impl<'w> Closure<'w> {
    pub fn new(lambda: &'w TypedLambda, span: Span) -> Self {
        Self { lambda, span }
    }

    pub fn lambda(&self) -> &'w TypedLambda {
        self.lambda
    }

    pub fn mentions(&self, local: BindingId) -> bool {
        let mut expressions = self.lambda.body.expressions();
        expressions.any(|expression| expression.mentions_local(local))
    }

    pub fn heading(&self, names: &LoanNames<'_>) -> String {
        format!("closure at {}", names.position(self.span))
    }
}
