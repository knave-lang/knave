use crate::core::BindingId;
use crate::types::{TypedBinder, TypedBlock, TypedBodyItem, TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub struct BindingScope<'e> {
    parameters: &'e [TypedBinder],
    body: ScopeBody<'e>,
}

#[derive(Clone, Copy)]
pub enum ScopeBody<'e> {
    Block(&'e TypedBlock),
    Value(&'e TypedExpr),
}

impl<'e> From<&'e TypedLambda> for BindingScope<'e> {
    fn from(lambda: &'e TypedLambda) -> Self {
        Self {
            parameters: &lambda.params,
            body: ScopeBody::Block(&lambda.body),
        }
    }
}

impl<'e> From<&'e TypedExpr> for BindingScope<'e> {
    fn from(value: &'e TypedExpr) -> Self {
        Self {
            parameters: &[],
            body: ScopeBody::Value(value),
        }
    }
}

impl<'e> BindingScope<'e> {
    pub fn body(&self) -> ScopeBody<'e> {
        self.body
    }

    pub fn parameter(&self, binding: BindingId) -> Option<&'e TypedBinder> {
        (self.parameters.iter()).find(|parameter| parameter.binding == binding)
    }

    pub fn binds_in_the_function_body(&self, binding: BindingId) -> bool {
        match self.body {
            ScopeBody::Block(block) => (block.items.iter()).any(
                |item| matches!(item, TypedBodyItem::Let(binder, _) if binder.binding == binding),
            ),
            ScopeBody::Value(_) => false,
        }
    }
}
