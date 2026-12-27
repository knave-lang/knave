use super::loan_names::LoanNames;
use super::point_id::PointId;
use crate::source::Span;
use crate::types::TypedLambda;

#[derive(Clone, Copy)]
pub struct Closure<'w> {
    lambda: &'w TypedLambda,
    span: Span,
    made_at: PointId,
}

impl<'w> Closure<'w> {
    pub fn new(lambda: &'w TypedLambda, span: Span, made_at: PointId) -> Self {
        Self {
            lambda,
            span,
            made_at,
        }
    }

    pub fn lambda(&self) -> &'w TypedLambda {
        self.lambda
    }

    pub fn made_at(&self) -> PointId {
        self.made_at
    }

    pub fn heading(&self, names: &LoanNames<'_>) -> String {
        format!("closure at {}", names.position(self.span))
    }
}
