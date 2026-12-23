use rustc_hash::FxHashSet;

use super::helper_closure::HelperClosure;
use super::helper_value::HelperValue;
use super::lambda_address::LambdaAddress;
use crate::types::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};

pub struct HelperClosures<'p, 'r> {
    returned: &'r FxHashSet<LambdaAddress>,
    helpers: Vec<HelperClosure<'p>>,
}

impl<'p, 'r> HelperClosures<'p, 'r> {
    pub fn bound_in(
        body: &'p TypedBlock,
        returned: &'r FxHashSet<LambdaAddress>,
    ) -> Vec<HelperClosure<'p>> {
        let mut found = Self {
            returned,
            helpers: Vec::new(),
        };
        found.block(body);
        found.helpers
    }

    fn block(&mut self, block: &'p TypedBlock) {
        for (position, item) in block.items.iter().enumerate() {
            self.expr(item.expr());
            if let TypedBodyItem::Let(binder, value) = item
                && let Some(closure) = HelperValue::closure_in(value)
                && self.returned.contains(&LambdaAddress::of(closure))
            {
                self.helpers.push(HelperClosure {
                    binding: binder.binding,
                    closure,
                    later: &block.items[position + 1..],
                });
            }
        }
    }

    fn expr(&mut self, expr: &'p TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(_) => {}
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.expr(&matched.value);
                matched.arms.iter().for_each(|arm| self.block(&arm.body));
            }
            _ => {
                for child in expr.children() {
                    self.expr(child);
                }
            }
        }
    }
}
