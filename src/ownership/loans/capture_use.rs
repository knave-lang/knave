use super::loan_place::LoanPlace;
use crate::core::ReferenceKind;
use crate::source::Span;

#[derive(Clone)]
pub struct CaptureUse {
    pub place: LoanPlace,
    pub kind: ReferenceKind,
    pub span: Span,
}
