use crate::core::BindingId;
use crate::types::{TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda};

pub struct BodyLets<'s, 'e> {
    expressions: &'s [&'e TypedExpr],
}

impl<'s, 'e> BodyLets<'s, 'e> {
    pub fn new(expressions: &'s [&'e TypedExpr]) -> Self {
        Self { expressions }
    }

    pub fn functions(&self) -> Vec<(BindingId, &'e TypedLambda)> {
        self.bindings()
            .filter_map(|(name, value)| match &value.kind {
                TypedExprKind::Fn(lambda) => Some((name, lambda.as_ref())),
                _ => None,
            })
            .collect()
    }

    pub fn bindings(&self) -> impl Iterator<Item = (BindingId, &'e TypedExpr)> + 's {
        (self.expressions.iter())
            .flat_map(|expr| Self::body_items(expr))
            .filter_map(|item| match item {
                TypedBodyItem::Let(binder, value) => Some((binder.binding, value)),
                TypedBodyItem::Expr(_) => None,
            })
    }

    fn body_items(expr: &'e TypedExpr) -> &'e [TypedBodyItem] {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => &lambda.body.items,
            TypedExprKind::Control(TypedControl::Block(block)) => &block.items,
            _ => &[],
        }
    }
}
