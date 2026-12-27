use std::ptr;

use rustc_hash::FxHashSet;

use crate::types::{TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};

#[derive(Default)]
pub struct DroppedControls {
    controls: FxHashSet<*const TypedControl>,
}

impl DroppedControls {
    pub fn record_in(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.record_in_block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.record_in_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                (matched.arms.iter()).for_each(|arm| self.record_in_block(&arm.body));
            }
            _ => {}
        }
    }

    pub fn include(&self, control: &TypedControl) -> bool {
        self.controls.contains(&ptr::from_ref(control))
    }

    fn record_in_block(&mut self, block: &TypedBlock) {
        let statements = block
            .items
            .split_last()
            .map_or(&[][..], |(_, before)| before);
        for statement in statements {
            if let TypedBodyItem::Expr(value) = statement {
                self.record(value);
            }
        }
    }

    fn record(&mut self, value: &TypedExpr) {
        if let TypedExprKind::Control(control) = &value.kind {
            self.controls.insert(ptr::from_ref(control));
            (control.results().into_iter()).for_each(|result| self.record(result));
        }
    }
}
