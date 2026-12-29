use crate::types::typed::{TypedExpr, TypedExprKind, TypedLambda};

pub(super) struct ResultLambdas<'e> {
    value: &'e TypedExpr,
}

impl<'e> ResultLambdas<'e> {
    pub(super) fn new(value: &'e TypedExpr) -> Self {
        Self { value }
    }

    pub(super) fn all(&self) -> Vec<&'e TypedLambda> {
        match &self.value.kind {
            TypedExprKind::Fn(lambda) => vec![lambda],
            TypedExprKind::Control(control) => (control.results().into_iter())
                .flat_map(|result| Self::new(result).all())
                .collect(),
            _ => Vec::new(),
        }
    }
}
