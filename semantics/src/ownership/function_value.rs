use super::parameter_adjustments::Adjustment;
use super::text::retyping::decided_text::DecidedText;
use crate::core::BindingId;
use crate::types::Type;

pub(super) enum FunctionValue {
    Named { binding: BindingId, ty: Type },
    Template { binding: BindingId, ty: Type },
}

impl FunctionValue {
    pub(super) fn binding(&self) -> BindingId {
        match self {
            Self::Named { binding, .. } | Self::Template { binding, .. } => *binding,
        }
    }

    pub(super) fn ty(&self) -> &Type {
        match self {
            Self::Named { ty, .. } | Self::Template { ty, .. } => ty,
        }
    }

    pub(super) fn needs_wrapper(&self, expected: &Type, adjustments: &[Adjustment]) -> bool {
        match self {
            Self::Named { ty, .. } => expected != ty,
            Self::Template { ty, .. } => {
                adjustments.iter().any(|adjustment| adjustment.changes())
                    || Self::holds_text_apart(expected, ty)
            }
        }
    }

    fn holds_text_apart(expected: &Type, actual: &Type) -> bool {
        let expected = expected.parameters().unwrap_or_default();
        let actual = actual.parameters().unwrap_or_default();
        (expected.iter().zip(actual)).any(|(expected, actual)| {
            DecidedText::of(expected).is_some()
                && DecidedText::of(actual).is_some()
                && expected.without_written_lifetimes() != actual.without_written_lifetimes()
        })
    }

    pub(super) fn reports_mismatch(&self, expected: &Type) -> bool {
        match self {
            Self::Named { .. } => true,
            Self::Template { ty, .. } => Self::holds_text_apart(expected, ty),
        }
    }
}
