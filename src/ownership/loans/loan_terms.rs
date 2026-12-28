use super::lent_extent::LentExtent;
use super::loan_origin::LoanOrigin;

#[derive(Clone, Copy, Default)]
pub struct LoanTerms {
    pub origin: LoanOrigin,
    pub extent: LentExtent,
}
