use rustc_hash::FxHashSet;

use super::call_borrows::CallBorrows;
use super::ending_block::EndingBlock;
use super::value_position::ValuePosition;
use crate::core::BindingId;
use crate::ownership::block_calls::{ConflictingArguments, MutableLocals};
use crate::types::owners::{LendingExpression, TemporaryScope};
use crate::types::{
    PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedPattern, TypedProgram,
    TypedStructExpr, Unborrowed,
};

pub(super) struct LastingPlaces<'e> {
    program: &'e TypedProgram,
    calls: &'e CallBorrows<'e>,
    mutable_locals: FxHashSet<BindingId>,
}

impl<'e> LastingPlaces<'e> {
    pub(super) fn in_value(
        program: &'e TypedProgram,
        calls: &'e CallBorrows<'e>,
        value: &TypedExpr,
    ) -> Self {
        let mut mutable_locals = MutableLocals::of(value);
        let mutable_functions = &program.ownership.mutable_function_bindings;
        mutable_locals.extend(mutable_functions.iter().copied());
        Self {
            program,
            calls,
            mutable_locals: mutable_locals.into_set(),
        }
    }

    pub(super) fn end_with(&self, value: &TypedExpr, position: ValuePosition) -> bool {
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(_) | TypedControl::If(..)) => {
                position == ValuePosition::Operand
            }
            _ => false,
        }
    }

    pub(super) fn end_before_the_next_statement(&self, local: &TypedExpr) -> bool {
        !self.program.type_holds_borrow(&local.ty) || !Self::lends_through(local)
    }

    fn lends_through(value: &TypedExpr) -> bool {
        let mut has_a_loan = false;
        LendingExpression::new(value).for_each_loan(TemporaryScope::Binding, |_| has_a_loan = true);
        has_a_loan
    }

    pub(super) fn ending_before(&self, value: &'e TypedExpr) -> Vec<EndingBlock<'e>> {
        match &value.kind {
            TypedExprKind::Call(callee, arguments)
                if self.keeps_arguments(PassedCall { callee, arguments }) =>
            {
                Vec::new()
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched_by_a_let(matched),
            TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Control(TypedControl::Block(_) | TypedControl::If(..))
            | TypedExprKind::Try { .. }
            | TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Struct(TypedStructExpr::New(..) | TypedStructExpr::Field(..)) => {
                Vec::new()
            }
            TypedExprKind::TraitObject(boxed, _) => vec![EndingBlock::Definition(boxed)],
            _ => (value.children().into_iter().map(EndingBlock::Value)).collect(),
        }
    }

    fn matched_by_a_let(&self, matched: &'e TypedMatch) -> Vec<EndingBlock<'e>> {
        TypedPattern::sole_sure_arm(matched, self.program)
            .map(|_| EndingBlock::Value(&matched.value))
            .into_iter()
            .collect()
    }

    fn keeps_arguments(&self, call: PassedCall) -> bool {
        match (&call.callee.kind, self.calls.template_of(call.callee)) {
            (TypedExprKind::Fn(_), _) => false,
            _ if self.may_store_an_argument(call) => false,
            (_, Some(template)) => template.keeps_temporaries(),
            _ => (ConflictingArguments::of(call).last(&self.mutable_locals)).is_none(),
        }
    }

    fn may_store_an_argument(&self, call: PassedCall) -> bool {
        let arguments = ConflictingArguments::of(call);
        (call.arguments.iter().enumerate()).any(|(position, argument)| {
            arguments.takes_mutably(position)
                && (self.program).type_holds_borrow(Unborrowed::of(&argument.value.ty))
        })
    }
}
