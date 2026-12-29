use crate::types::TypedExpr;
use crate::types::owners::ExtendedTemporaries;

pub(super) enum DroppedTemporaries<'p> {
    All,
    NotExtended(ExtendedTemporaries<'p>),
}

impl DroppedTemporaries<'_> {
    pub(super) fn are_all(&self) -> bool {
        matches!(self, Self::All)
    }

    pub(super) fn include(&self, temporary: &TypedExpr) -> bool {
        match self {
            Self::All => true,
            Self::NotExtended(extended) => !extended.include(temporary),
        }
    }
}
