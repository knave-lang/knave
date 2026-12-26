use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::TypedExpr;

pub enum DroppedStorage<'p> {
    Local(BindingId),
    Temporary(&'p TypedExpr),
}

pub struct ReportedLocalBorrow<'p> {
    pub dropped: DroppedStorage<'p>,
    pub diagnostic: Diagnostic,
}

impl<'p> DroppedStorage<'p> {
    pub fn of(borrowed: &'p TypedExpr) -> Self {
        match borrowed.place_root() {
            Some(root) => Self::Local(root),
            None => Self::Temporary(borrowed),
        }
    }
}
