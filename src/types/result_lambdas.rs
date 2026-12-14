use super::typed::{TypedExpr, TypedExprKind, TypedLambda};

pub(super) struct ResultLambdas<'e> {
    value: &'e TypedExpr,
}

impl<'e> ResultLambdas<'e> {
    pub(super) fn new(value: &'e TypedExpr) -> Self {
        Self { value }
    }

    pub(super) fn all(&self) -> Vec<&'e TypedLambda> {
        match &self.value.let_block_value().unwrap_or(self.value).kind {
            TypedExprKind::Fn(lambda) => vec![lambda],
            TypedExprKind::Control(control) => control
                .tails()
                .into_iter()
                .flat_map(|tail| Self::new(tail).all())
                .collect(),
            _ => Vec::new(),
        }
    }
}
