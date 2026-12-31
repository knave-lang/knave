use crate::types::{PassedCall, TypedBlock, TypedControl, TypedExpr, TypedExprKind};

#[derive(Default)]
pub struct StraightPath<'e> {
    values: Vec<&'e TypedExpr>,
}

impl<'e> StraightPath<'e> {
    pub fn through(block: &'e TypedBlock) -> Self {
        let mut path = Self::default();
        path.follow_block(block);
        path
    }

    pub fn calls(&self) -> impl Iterator<Item = PassedCall<'e>> {
        self.values.iter().filter_map(|value| PassedCall::of(value))
    }

    fn follow_block(&mut self, block: &'e TypedBlock) {
        for value in block.expressions() {
            self.follow(value);
        }
    }

    fn follow(&mut self, value: &'e TypedExpr) {
        self.values.push(value);
        match &value.kind {
            TypedExprKind::Fn(_) => {}
            TypedExprKind::Control(TypedControl::Block(block)) => self.follow_block(block),
            TypedExprKind::Control(TypedControl::If(condition, ..)) => self.follow(condition),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.follow(&matched.value),
            _ => {
                for part in value.children() {
                    self.follow(part);
                }
            }
        }
    }
}
