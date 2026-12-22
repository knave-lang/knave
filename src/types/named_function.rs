use super::passing::PassedCall;
use super::typed::{TypedBodyItem, TypedDefinition, TypedExprKind, TypedLambda};
use crate::core::NamedFunction;

impl TypedDefinition {
    pub fn named_function(&self) -> Option<NamedFunction> {
        self.function()?.origin.named_function()
    }

    pub fn built_call(&self) -> Option<PassedCall<'_>> {
        self.named_function()?;
        match self.function()?.body.items.as_slice() {
            [TypedBodyItem::Expr(call)] => PassedCall::of(call),
            _ => None,
        }
    }

    fn function(&self) -> Option<&TypedLambda> {
        match &self.value.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }
}
