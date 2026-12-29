use super::sure_operands::SureOperands;
use crate::types::{PassedCall, TypedBlock, TypedControl, TypedExpr, TypedExprKind};

pub struct RunForms<'e> {
    pub values: Vec<&'e TypedExpr>,
    pub blocks: Vec<&'e TypedBlock>,
}

pub struct RunFormSearch<'r, 'p, 'e> {
    operands: &'r SureOperands<'p>,
    found: RunForms<'e>,
}

impl<'r, 'p, 'e> RunFormSearch<'r, 'p, 'e> {
    pub fn new(operands: &'r SureOperands<'p>) -> Self {
        let found = RunForms {
            values: Vec::new(),
            blocks: Vec::new(),
        };
        Self { operands, found }
    }

    pub fn in_block(mut self, block: &'e TypedBlock) -> RunForms<'e> {
        self.collect_block(block);
        self.found
    }

    pub fn in_value(mut self, value: &'e TypedExpr) -> RunForms<'e> {
        self.collect(value);
        self.found
    }

    fn collect(&mut self, value: &'e TypedExpr) {
        self.found.values.push(value);
        match &value.kind {
            TypedExprKind::Fn(_) => {}
            TypedExprKind::Call(callee, arguments) => {
                self.collect(callee);
                for (_, argument) in self.operands.evaluated(&PassedCall { callee, arguments }) {
                    self.collect(&argument.value);
                }
            }
            TypedExprKind::Control(TypedControl::Block(block)) => self.collect_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.collect(&matched.value);
                for arm in &matched.arms {
                    self.collect_block(&arm.body);
                }
            }
            _ => self.collect_each(value.children()),
        }
    }

    fn collect_block(&mut self, block: &'e TypedBlock) {
        self.found.blocks.push(block);
        self.collect_each(block.expressions());
    }

    fn collect_each(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) {
        for value in values {
            self.collect(value);
        }
    }
}
