use super::body_flows::BodyFlows;
use crate::types::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch};

pub(super) struct NestedAliases<'f, 'r> {
    flows: &'f mut BodyFlows<'r>,
}

impl<'f, 'r> NestedAliases<'f, 'r> {
    pub(super) fn collected_by(flows: &'f mut BodyFlows<'r>) -> Self {
        Self { flows }
    }

    pub(super) fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.expr(value);
                    self.flows.alias([binder.binding], value);
                }
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            _ => {
                for child in expr.children() {
                    self.expr(child);
                }
            }
        }
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            let binders = arm.pattern.binders().into_iter();
            (self.flows).alias(binders.map(|binder| binder.binding), &matched.value);
            self.block(&arm.body);
        }
    }
}
