use super::lent_lifetimes::LentLifetimes;
use super::loan_shape::LoanShape;
use crate::core::BindingId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeclaredShape {
    pub owner: BindingId,
    pub lent: LentLifetimes,
    pub arguments: Vec<LoanShape>,
}
