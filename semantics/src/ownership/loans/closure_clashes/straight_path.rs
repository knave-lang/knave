use crate::types::{TypedBlock, TypedControl, TypedExpr, TypedExprKind};

#[derive(Default)]
pub struct StraightPath<'e> {
    pub values: Vec<&'e TypedExpr>,
    pub blocks: Vec<&'e TypedBlock>,
}

impl<'e> StraightPath<'e> {
    pub fn through_block(block: &'e TypedBlock) -> Self {
        let mut path = Self::default();
        path.follow_block(block);
        path
    }

    pub fn through(value: &'e TypedExpr) -> Self {
        let mut path = Self::default();
        path.follow(value);
        path
    }

    fn follow_block(&mut self, block: &'e TypedBlock) {
        self.blocks.push(block);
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
