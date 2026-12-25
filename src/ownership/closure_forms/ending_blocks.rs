use rustc_hash::FxHashSet;

use super::borrow_depth::BorrowDepth;
use super::call_borrows::CallBorrows;
use super::ending_block::EndingBlock;
use super::value_position::ValuePosition;
use crate::core::BindingId;
use crate::ownership::block_calls::{ConflictingArguments, MutableLocals};
use crate::types::{
    PassedCall, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedProgram,
};

pub(super) struct EndingBlocks<'e> {
    program: &'e TypedProgram,
    calls: &'e CallBorrows<'e>,
    mutable_locals: FxHashSet<BindingId>,
    found: Vec<EndingBlock<'e>>,
}

impl<'e> EndingBlocks<'e> {
    pub(super) fn in_value(
        program: &'e TypedProgram,
        calls: &'e CallBorrows<'e>,
        value: &'e TypedExpr,
    ) -> Vec<EndingBlock<'e>> {
        let mut mutable_locals = MutableLocals::of(value);
        let mutable_functions = &program.ownership.mutable_function_bindings;
        mutable_locals.extend(mutable_functions.iter().copied());
        let mut blocks = Self {
            program,
            calls,
            mutable_locals: mutable_locals.into_set(),
            found: Vec::new(),
        };
        blocks.value(value, ValuePosition::Operand);
        blocks.found
    }

    fn kept_value(&mut self, value: &'e TypedExpr) {
        let position = if self.program.type_holds_borrow(&value.ty) {
            ValuePosition::Kept
        } else {
            ValuePosition::Operand
        };
        self.value(value, position);
    }

    fn value(&mut self, value: &'e TypedExpr, position: ValuePosition) {
        if self.ends_its_temporaries(value, position) {
            self.found.push(EndingBlock::Value(value));
        }
        match &value.kind {
            TypedExprKind::Fn(function) => self.block(&function.body, ValuePosition::Kept),
            TypedExprKind::Control(control) => self.control(control, position),
            _ => match PassedCall::of(value) {
                Some(call) => self.call(call, position),
                None => self.parts(value, position),
            },
        }
    }

    fn ends_its_temporaries(&self, value: &TypedExpr, position: ValuePosition) -> bool {
        let is_operand = position == ValuePosition::Operand;
        match PassedCall::of(value) {
            Some(call) if TypedLambda::inlinable_literal(call.callee).is_some() => is_operand,
            Some(call) => self.names_its_arguments_first(call),
            None => is_operand && Self::is_a_block_or_branch(value),
        }
    }

    fn is_a_block_or_branch(value: &TypedExpr) -> bool {
        matches!(
            value.kind,
            TypedExprKind::Control(TypedControl::Block(_) | TypedControl::If(..))
        )
    }

    fn names_its_arguments_first(&self, call: PassedCall) -> bool {
        !self.program.template_borrows.is_template(call.callee)
            && (ConflictingArguments::of(call).last(&self.mutable_locals)).is_some()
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
                    if position == ValuePosition::Operand {
                        self.found.push(EndingBlock::Arm(arm));
                    }
                    self.block(&arm.body, position);
                }
            }
        }
    }

    fn call(&mut self, call: PassedCall<'e>, position: ValuePosition) {
        match &call.callee.kind {
            TypedExprKind::Fn(function) => self.block(&function.body, position),
            _ => self.value(call.callee, ValuePosition::Operand),
        }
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
}
