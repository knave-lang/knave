use crate::types::ty::Type;

pub(in crate::types::instantiation) enum PassedType {
    Emitted(Type),
    OfUnfinishedNeed { need: Option<usize>, held: Type },
}

impl PassedType {
    pub(in crate::types::instantiation) fn emitted(&self) -> Option<&Type> {
        match self {
            Self::Emitted(emitted) => Some(emitted),
            Self::OfUnfinishedNeed { .. } => None,
        }
    }

    pub(in crate::types::instantiation) fn emitted_or_held(&self) -> &Type {
        match self {
            Self::Emitted(ty) | Self::OfUnfinishedNeed { held: ty, .. } => ty,
        }
    }
}
