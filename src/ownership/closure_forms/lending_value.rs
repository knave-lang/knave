use super::passage::Passage;
use super::sought_borrow::SoughtBorrow;
use crate::types::TypedExpr;

pub(super) struct LendingValue<'e> {
    pub value: &'e TypedExpr,
    pub sought: SoughtBorrow,
    pub passage: Passage,
}
