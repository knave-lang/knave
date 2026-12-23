use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::owners::LiftedOwners;
use crate::types::{PassedCall, TypedExpr, TypedExprKind};

pub struct ScopeEnd {
    pub point: PointId,
    pub dropped: Vec<DroppedLoan>,
    pub yielded: Option<YieldedValue>,
}

pub struct DroppedLoan {
    pub loan: LoanId,
    pub value: DroppedOwner,
}

#[derive(Clone, Copy)]
pub struct LocalOwner {
    pub binding: BindingId,
    pub named_at: Span,
    pub built_at: Option<Span>,
    pub may_be_read_past: bool,
}

#[derive(Clone, Copy)]
pub enum DroppedOwner {
    Temporary(Span),
    Local(LocalOwner),
}

#[derive(Clone)]
pub struct YieldedValue {
    pub held: Holdings,
    pub written_at: Span,
    pub form: YieldingForm,
    pub call: YieldedCall,
}

#[derive(Clone, Copy)]
pub struct Yielding<'e> {
    pub tail: Option<&'e TypedExpr>,
    pub form: YieldingForm,
}

impl Yielding<'_> {
    pub fn value(self, held: &Holdings) -> Option<YieldedValue> {
        let tail = self.tail?;
        Some(YieldedValue {
            held: held.clone(),
            written_at: tail.span,
            form: self.form,
            call: YieldedCall::of(tail),
        })
    }
}

#[derive(Clone, Copy)]
pub enum YieldedCall {
    Absent,
    Written(Span),
    PassedWhole(Span),
}

impl YieldedCall {
    pub fn of(tail: &TypedExpr) -> Self {
        match PassedCall::of(tail) {
            Some(call) if !matches!(call.callee.kind, TypedExprKind::Fn(_)) => {
                Self::Written(tail.span)
            }
            _ => Self::Absent,
        }
    }

    pub fn passed_whole(self) -> Self {
        match self {
            Self::Written(span) => Self::PassedWhole(span),
            Self::Absent | Self::PassedWhole(_) => self,
        }
    }

    pub fn passes_whole(self, lent: Span) -> bool {
        matches!(self, Self::PassedWhole(call) if call.contains(lent))
    }
}

#[derive(Clone, Copy)]
pub enum YieldingForm {
    Block,
    Branch,
    Loop,
}

impl ScopeEnd {
    pub fn keep_lifted(&mut self, owners: &LiftedOwners<'_, '_>) {
        (self.dropped).retain(|dropped| !dropped.value.is_lifted_by(owners));
    }
}

impl DroppedOwner {
    pub fn may_be_read_past(self) -> bool {
        matches!(self, Self::Local(owner) if owner.may_be_read_past)
    }

    fn is_lifted_by(self, owners: &LiftedOwners<'_, '_>) -> bool {
        match self {
            Self::Temporary(built) => owners.keep_value(built),
            Self::Local(owner) => {
                (owners.locals().iter()).any(|local| local.binding == owner.binding)
            }
        }
    }
}
