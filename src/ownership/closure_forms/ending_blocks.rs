use super::borrow_depth::BorrowDepth;
use super::call_borrows::CallBorrows;
use super::ending_block::EndingBlock;
use super::lasting_places::LastingPlaces;
use super::value_position::ValuePosition;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TailCalls, TypedBlock, TypedBodyItem, TypedControl, TypedDefinition, TypedExpr,
    TypedExprKind, TypedLambda, TypedProgram,
};

pub(super) struct EndingBlocks<'e> {
    calls: &'e CallBorrows<'e>,
    places: LastingPlaces<'e>,
    found: Vec<EndingBlock<'e>>,
}

impl<'e> EndingBlocks<'e> {
    pub(super) fn in_definition(
        program: &'e TypedProgram,
        calls: &'e CallBorrows<'e>,
        definition: &'e TypedDefinition,
    ) -> Vec<EndingBlock<'e>> {
        let mut blocks = Self {
            calls,
            places: LastingPlaces::in_value(program, calls, &definition.value),
            found: Vec::new(),
        };
        match &definition.value.kind {
            TypedExprKind::Fn(function) => blocks.function(Some(definition.binding), function),
            _ => blocks.value(&definition.value, ValuePosition::Operand),
        }
        blocks.found
    }

    fn value(&mut self, value: &'e TypedExpr, position: ValuePosition) {
        if self.places.end_with(value, position) {
            self.found.push(EndingBlock::Value(value));
        }
        if let TypedExprKind::Control(TypedControl::Block(_)) = &value.kind {
            self.found.push(EndingBlock::KeptValue(value));
        }
        let ending = self.places.ending_before(value);
        self.found
            .extend(ending.into_iter().map(EndingBlock::Value));
        match &value.kind {
            TypedExprKind::Fn(closure) => self.function(None, closure),
            TypedExprKind::Control(control) => self.control(control, position),
            _ => match PassedCall::of(value) {
                Some(call) => self.call(call, position),
                None => self.parts(value, position),
            },
        }
    }

    fn function(&mut self, name: Option<BindingId>, function: &'e TypedLambda) {
        self.next_turns(name, function);
        self.found
            .extend(function.body.tail().map(EndingBlock::Value));
        self.block(&function.body, ValuePosition::Operand);
    }

    fn next_turns(&mut self, name: Option<BindingId>, function: &'e TypedLambda) {
        let turns = TailCalls::of(name, function);
        let next_values = turns.arguments().iter().copied().flatten();
        self.found
            .extend(next_values.map(|next| EndingBlock::Turn(function, &next.value)));
    }

    fn block(&mut self, block: &'e TypedBlock, position: ValuePosition) {
        let last = block.items.len().saturating_sub(1);
        for (index, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(_, value) => self.kept_value(value),
                TypedBodyItem::Expr(value) if index == last => self.value(value, position),
                TypedBodyItem::Expr(value) => self.value(value, ValuePosition::Operand),
            }
        }
    }

    fn control(&mut self, control: &'e TypedControl, position: ValuePosition) {
        match control {
            TypedControl::Block(block) => self.block(block, position),
            TypedControl::If(test, then, otherwise) => {
                self.value(test, ValuePosition::Operand);
                self.value(then, position);
                self.value(otherwise, position);
            }
            TypedControl::Match(matched) => {
                self.part(&matched.value, position);
                for arm in &matched.arms {
                    self.found.push(match position {
                        ValuePosition::Operand => EndingBlock::Arm(arm),
                        ValuePosition::Kept => EndingBlock::KeptArm(arm),
                    });
                    self.block(&arm.body, position);
                }
            }
        }
    }

    fn call(&mut self, call: PassedCall<'e>, position: ValuePosition) {
        self.value(call.callee, ValuePosition::Operand);
        let lent: Vec<usize> = (self
            .calls
            .held_by_result(call, BorrowDepth::OUTERMOST)
            .each())
        .map(|borrowing| borrowing.position)
        .collect();
        for (index, argument) in call.arguments.iter().enumerate() {
            if lent.contains(&index) {
                self.part(&argument.value, position);
            } else {
                self.value(&argument.value, ValuePosition::Operand);
            }
        }
    }

    fn parts(&mut self, value: &'e TypedExpr, position: ValuePosition) {
        for part in value.children() {
            self.part(part, position);
        }
    }

    fn part(&mut self, part: &'e TypedExpr, position: ValuePosition) {
        match position {
            ValuePosition::Kept => self.kept_value(part),
            ValuePosition::Operand => self.value(part, ValuePosition::Operand),
        }
    }

    fn kept_value(&mut self, value: &'e TypedExpr) {
        if self.places.end_before_the_next_statement(value) {
            self.found.push(EndingBlock::Value(value));
            self.value(value, ValuePosition::Operand);
        } else {
            self.value(value, ValuePosition::Kept);
        }
    }
}
