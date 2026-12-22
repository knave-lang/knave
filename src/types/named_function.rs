use super::typed::{TypedDefinition, TypedExprKind, TypedLeaf};
use crate::core::BindingId;

impl TypedDefinition {
    pub fn named_function(&self) -> Option<BindingId> {
        let TypedExprKind::Fn(lambda) = &self.value.kind else {
            return None;
        };
        let TypedExprKind::Call(callee, _) = &lambda.body.tail()?.kind else {
            return None;
        };
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) if callee.span == self.value.span => {
                Some(function)
            }
            _ => None,
        }
    }
}
