use super::changed_owner::ChangedOwner;
use super::held_loans::HeldLoans;
use super::loan_types::LoanTypes;
use crate::core::ReferenceKind;
use crate::types::borrow_rules::BorrowRules;
use crate::types::passing::PassedCall;
use crate::types::typed::{
    Borrow, TypedArgument, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedStructExpr,
};

pub(super) struct LentLoans<'l> {
    held: &'l HeldLoans,
    types: LoanTypes<'l>,
    owner: &'l ChangedOwner<'l>,
}

impl<'l> LentLoans<'l> {
    pub(super) fn new(
        held: &'l HeldLoans,
        types: LoanTypes<'l>,
        owner: &'l ChangedOwner<'l>,
    ) -> Self {
        Self { held, types, owner }
    }

    pub(super) fn lent_by(&self, expr: &TypedExpr) -> Option<ReferenceKind> {
        (self.types.may_hold(&expr.ty))
            .then(|| self.lent_by_able(expr))
            .flatten()
    }

    fn lent_by_able(&self, expr: &TypedExpr) -> Option<ReferenceKind> {
        match &expr.kind {
            TypedExprKind::Leaf(_) | TypedExprKind::Deref(_) => self.lent_by_place(expr),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lent_by_place(owner),
            TypedExprKind::Borrow(kind, place) => self.lent_as(*kind, place),
            TypedExprKind::Fn(_) => self.captured_by(expr),
            TypedExprKind::Control(control) => self.lent_by_control(control),
            _ => self.lent_by_parts(expr),
        }
    }

    fn lent_by_parts(&self, expr: &TypedExpr) -> Option<ReferenceKind> {
        match PassedCall::of(expr) {
            Some(call) => self.lent_by_call(call),
            None => {
                HeldLoans::strongest(expr.children().into_iter().map(|part| self.lent_by(part)))
            }
        }
    }

    pub(super) fn lent_by_argument(&self, argument: &TypedArgument) -> Option<ReferenceKind> {
        match argument.borrow {
            Borrow::Shared => self.lent_as(ReferenceKind::Shared, &argument.value),
            Borrow::Mutable => self.lent_as(ReferenceKind::Mutable, &argument.value),
            Borrow::Deref(levels) => (self.types)
                .may_hold(&BorrowRules::without_references(&argument.value.ty, levels))
                .then(|| self.lent_by_able(&argument.value))
                .flatten(),
            _ => self.lent_by(&argument.value),
        }
    }

    pub(super) fn lent_by_arguments(&self, arguments: &[TypedArgument]) -> Option<ReferenceKind> {
        HeldLoans::strongest((arguments.iter()).map(|argument| self.lent_by_argument(argument)))
    }

    pub(super) fn lent_by_place(&self, expr: &TypedExpr) -> Option<ReferenceKind> {
        match (expr.place_root(), &expr.kind) {
            (Some(root), _) if self.owner.is(root) => Some(ReferenceKind::Shared),
            (Some(root), _) => self.held.kind(root),
            (None, TypedExprKind::Deref(owner))
            | (None, TypedExprKind::Struct(TypedStructExpr::Field(owner, _))) => {
                self.lent_by_place(owner)
            }
            (None, TypedExprKind::Leaf(_)) => None,
            (None, _) => self.lent_by(expr),
        }
    }

    fn lent_as(&self, kind: ReferenceKind, place: &TypedExpr) -> Option<ReferenceKind> {
        match place.place_root() {
            Some(root) if self.owner.is(root) => Some(kind),
            _ => self.lent_by_place(place),
        }
    }

    fn lent_by_call(&self, call: PassedCall) -> Option<ReferenceKind> {
        HeldLoans::strongest([
            self.lent_by_arguments(call.arguments),
            self.lent_by(call.callee),
        ])
    }

    fn lent_by_control(&self, control: &TypedControl) -> Option<ReferenceKind> {
        match control {
            TypedControl::Block(block) => self.lent_by_block(block),
            TypedControl::If(_, then, otherwise) => {
                HeldLoans::strongest([self.lent_by(then), self.lent_by(otherwise)])
            }
            TypedControl::Match(matched) => {
                HeldLoans::strongest((matched.arms.iter()).map(|arm| self.lent_by_block(&arm.body)))
            }
        }
    }

    fn lent_by_block(&self, block: &TypedBlock) -> Option<ReferenceKind> {
        self.lent_by(block.items.last()?.expr())
    }

    fn captured_by(&self, closure: &TypedExpr) -> Option<ReferenceKind> {
        let holders = self.held.holders_in(closure);
        if self.owner.is_changed_in(closure)
            || holders.iter().any(|holder| self.held.is_changing(*holder))
        {
            Some(ReferenceKind::Mutable)
        } else if self.owner.is_read_in(closure) || !holders.is_empty() {
            Some(ReferenceKind::Shared)
        } else {
            None
        }
    }
}
