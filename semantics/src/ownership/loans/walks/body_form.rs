use crate::ownership::loans::body_walk::BodyWalk;
use crate::ownership::loans::finished_body::FinishedBody;
use crate::types::{TypedDefinition, TypedExpr, TypedExprKind, TypedLambda};

#[derive(Clone, Copy)]
pub enum BodyForm<'p> {
    Function(&'p TypedDefinition, &'p TypedLambda),
    Closure(&'p TypedLambda),
    Value(&'p TypedExpr),
}

impl<'p> BodyForm<'p> {
    pub fn finished(self, walk: BodyWalk<'p>) -> FinishedBody<'p> {
        match self {
            Self::Function(definition, lambda) => walk.finished_function(definition, lambda),
            Self::Closure(lambda) => walk.finished(lambda),
            Self::Value(value) => walk.finished_value(value),
        }
    }

    pub fn steps(self) -> Vec<&'p TypedExpr> {
        match self {
            Self::Function(_, lambda) | Self::Closure(lambda) => {
                lambda.body.expressions().collect()
            }
            Self::Value(value) => vec![value],
        }
    }
}

impl<'p> From<&'p TypedDefinition> for BodyForm<'p> {
    fn from(definition: &'p TypedDefinition) -> Self {
        match &definition.value.kind {
            TypedExprKind::Fn(lambda) => Self::Function(definition, lambda),
            _ => Self::Value(&definition.value),
        }
    }
}
