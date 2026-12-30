use crate::types::{ReturnedValues, TypedExpr};

pub struct LoanAnnotation;

impl LoanAnnotation {
    const REBORROWED: &'static str = ": &mut _";

    pub fn of(loan: &TypedExpr) -> &'static str {
        if ReturnedValues::mutable_places_of(loan).is_empty() {
            ""
        } else {
            Self::REBORROWED
        }
    }
}
