use crate::types::ty::Type;

pub(super) enum PassedType {
    Emitted(Type),
    OfUnfinishedNeed { need: Option<usize>, held: Type },
}

impl PassedType {
    pub(super) fn emitted(&self) -> Option<&Type> {
        match self {
            Self::Emitted(emitted) => Some(emitted),
            Self::OfUnfinishedNeed { .. } => None,
        }
    }

    pub(super) fn emitted_or_held(&self) -> &Type {
        match self {
            Self::Emitted(ty) | Self::OfUnfinishedNeed { held: ty, .. } => ty,
        }
    }
}
