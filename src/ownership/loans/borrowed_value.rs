use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use crate::core::ReferenceKind;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct BorrowedValue<'w> {
    pub kind: ReferenceKind,
    pub value: &'w TypedExpr,
}

impl BorrowedValue<'_> {
    pub fn lending(&self) -> Option<Lending> {
        let place = LoanPlace::of(self.value)?;
        Some(Lending::new(
            place,
            <dyn LoanKind>::of(self.kind),
            self.value.span,
        ))
    }
}
