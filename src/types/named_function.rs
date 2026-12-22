use super::typed::{TypedDefinition, TypedExprKind};
use crate::core::BindingId;

impl TypedDefinition {
    pub fn named_function(&self) -> Option<BindingId> {
        match &self.value.kind {
            TypedExprKind::Fn(lambda) => lambda.origin.named_function(),
            _ => None,
        }
    }
}
