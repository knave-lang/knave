use super::defaulted_result::DefaultedResult;
use super::unify_error::UnifyError;
use crate::types::literal_kind::LiteralKind;
use crate::types::ty::Type;

#[derive(Clone, Copy, Default)]
pub(in crate::types) enum LiteralDemand {
    #[default]
    Nothing,
    Literal(LiteralKind),
    Result(DefaultedResult),
}

impl LiteralDemand {
    pub(super) fn kind(self) -> Option<LiteralKind> {
        match self {
            Self::Nothing => None,
            Self::Literal(kind) => Some(kind),
            Self::Result(result) => LiteralKind::defaulting_to(result.default),
        }
    }

    pub(in crate::types) fn defaulted_result(self) -> Option<DefaultedResult> {
        match self {
            Self::Result(result) => Some(result),
            Self::Nothing | Self::Literal(_) => None,
        }
    }

    pub(super) fn merged(self, other: Self) -> Result<Self, UnifyError> {
        match (self, other) {
            (Self::Nothing, demand) | (demand, Self::Nothing) => Ok(demand),
            (Self::Literal(_), Self::Literal(_)) => self.merged_kind(other).map(Self::Literal),
            (_, result @ Self::Result(_)) | (result, _) => {
                let merged = self.merged_kind(other)?;
                let keeps_default = [self, other].iter().all(|side| side.allows(merged));
                keeps_default.then_some(result).ok_or(UnifyError::Mismatch)
            }
        }
    }

    pub(super) fn check(self, value: &Type) -> Result<(), UnifyError> {
        match self {
            Self::Nothing => Ok(()),
            Self::Literal(kind) if matches!(value, Type::Generic(_)) || kind.accepts(value) => {
                Ok(())
            }
            Self::Literal(_) => Err(UnifyError::RefusedByLiteral),
            Self::Result(result) if *value == Type::Primitive(result.default) => Ok(()),
            Self::Result(_) => Err(UnifyError::Mismatch),
        }
    }

    fn merged_kind(self, other: Self) -> Result<LiteralKind, UnifyError> {
        LiteralKind::merge(self.kind(), other.kind()).ok_or(UnifyError::Mismatch)
    }

    fn allows(self, merged: LiteralKind) -> bool {
        self.defaulted_result().is_none() || self.kind() == Some(merged)
    }
}

impl From<LiteralKind> for LiteralDemand {
    fn from(kind: LiteralKind) -> Self {
        Self::Literal(kind)
    }
}
