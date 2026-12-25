use super::loan_names::LoanNames;
use crate::source::Span;
use crate::types::TypedLambda;

#[derive(Clone, Copy)]
pub struct Closure<'w> {
    lambda: &'w TypedLambda,
    span: Span,
    is_named: bool,
}

impl<'w> Closure<'w> {
    pub fn new(lambda: &'w TypedLambda, span: Span) -> Self {
        Self {
            lambda,
            span,
            is_named: false,
        }
    }

    pub fn name_if(&mut self, named: &TypedLambda) {
        self.is_named |= std::ptr::eq(self.lambda, named);
    }

    pub fn is_named(&self) -> bool {
        self.is_named
    }

    pub fn lambda(&self) -> &'w TypedLambda {
        self.lambda
    }

    pub fn heading(&self, names: &LoanNames<'_>) -> String {
        format!("closure at {}", names.position(self.span))
    }
}
