use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use crate::core::ReferenceKind;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct BorrowedValue<'w> {
    kind: ReferenceKind,
    value: &'w TypedExpr,
    temporary: &'w TypedExpr,
}

impl<'w> BorrowedValue<'w> {
    pub fn new(kind: ReferenceKind, value: &'w TypedExpr) -> Self {
        Self {
            kind,
            value,
            temporary: value,
        }
    }

    pub fn shared_field(field: &'w TypedExpr) -> Self {
        Self {
            temporary: LoanPlace::field_nearest_the_root(field),
            ..Self::new(ReferenceKind::Shared, field)
        }
    }

    pub fn value(&self) -> &'w TypedExpr {
        self.value
    }

    pub fn temporary(&self) -> &'w TypedExpr {
        self.temporary
    }

    pub fn lending(&self) -> Option<Lending> {
        let place = LoanPlace::of(self.value)?;
        Some(Lending::new(
            place,
            <dyn LoanKind>::of(self.kind),
            self.value.span,
        ))
    }
}
