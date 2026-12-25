use super::borrow_site::BorrowSite;
use super::sought_borrow::SoughtBorrow;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct SearchedBorrow<'e> {
    pub site: BorrowSite<'e>,
    pub sought: SoughtBorrow,
}
