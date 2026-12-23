use std::hash::{Hash, Hasher};
use std::ptr;

use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub(super) enum BorrowSite<'e> {
    Local(BindingId),
    Value(&'e TypedExpr),
}

impl PartialEq for BorrowSite<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Local(local), Self::Local(other)) => local == other,
            (Self::Value(value), Self::Value(other)) => ptr::eq(*value, *other),
            _ => false,
        }
    }
}

impl Eq for BorrowSite<'_> {}

impl Hash for BorrowSite<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Local(local) => local.hash(state),
            Self::Value(value) => ptr::hash(*value, state),
        }
    }
}
