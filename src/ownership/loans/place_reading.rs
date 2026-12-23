use super::loan_place::LoanPlace;
use crate::source::Span;

pub struct PlaceReading {
    pub place: LoanPlace,
    pub span: Span,
}
