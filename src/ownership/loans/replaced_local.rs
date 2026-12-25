use super::loan_place::LoanPlace;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{Type, TypedArgument, TypedExpr, TypedExprKind, WholeWrite};

pub struct ReplacedLocal<'w> {
    binding: BindingId,
    place: &'w TypedExpr,
    value: &'w TypedArgument,
}

impl<'w> ReplacedLocal<'w> {
    pub fn of(expr: &'w TypedExpr) -> Option<Self> {
        let TypedExprKind::Assign(assignment) = &expr.kind else {
            return None;
        };
        let replaced = WholeWrite::of(assignment)?.replaced_place()?;
        replaced.path.is_empty().then(|| Self {
            binding: replaced.root,
            place: Self::beneath_a_written_borrow(&assignment.place().value),
            value: assignment.value(),
        })
    }

    fn beneath_a_written_borrow(place: &TypedExpr) -> &TypedExpr {
        match &place.kind {
            TypedExprKind::Borrow(_, inner) => inner,
            _ => place,
        }
    }

    pub fn binding(&self) -> BindingId {
        self.binding
    }

    pub fn place(&self) -> Option<LoanPlace> {
        LoanPlace::of(self.place)
    }

    pub fn ty(&self) -> &'w Type {
        &self.place.ty
    }

    pub fn span(&self) -> Span {
        self.place.span
    }

    pub fn value(&self) -> &'w TypedArgument {
        self.value
    }
}
