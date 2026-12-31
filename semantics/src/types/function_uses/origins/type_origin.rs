use super::brought_type::BroughtType;
use super::passing_step::PassingStep;
use crate::types::ty::Type;

#[derive(Clone)]
pub(in crate::types) enum TypeOrigin {
    Brought(BroughtType),
    Default(Type),
}

impl TypeOrigin {
    pub(in crate::types) fn ty(&self) -> &Type {
        match self {
            Self::Brought(brought) => brought.ty(),
            Self::Default(ty) => ty,
        }
    }

    pub(super) fn through(&self, step: PassingStep) -> Self {
        match self {
            Self::Brought(brought) => Self::Brought(brought.through(step)),
            Self::Default(ty) => Self::Default(ty.clone()),
        }
    }

    pub(in crate::types) fn precedes(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Brought(brought), Self::Brought(other)) => brought.precedes(other),
            (Self::Brought(_), Self::Default(_)) => true,
            (Self::Default(_), _) => false,
        }
    }
}
