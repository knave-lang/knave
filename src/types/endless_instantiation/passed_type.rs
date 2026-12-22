use crate::types::ty::Type;

pub(super) enum PassedType {
    Emitted(Type),
    OfUnfinishedNeed(usize),
}

impl PassedType {
    pub(super) fn emitted(&self) -> Option<&Type> {
        match self {
            Self::Emitted(emitted) => Some(emitted),
            Self::OfUnfinishedNeed(_) => None,
        }
    }
}
