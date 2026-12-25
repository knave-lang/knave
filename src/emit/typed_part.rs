use super::demand::Demand;
use crate::source::Span;
use crate::types::{TypedBlock, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub(super) enum TypedPart<'e> {
    Value(&'e TypedExpr),
    Operand(&'e TypedExpr, Span),
    Body(&'e TypedBlock),
}

impl TypedPart<'_> {
    pub(super) fn operand_of(self, operation: Span) -> Self {
        match self {
            Self::Value(value) => Self::Operand(value, operation),
            part => part,
        }
    }

    pub(super) fn with_closures_last(
        parts: Vec<(Self, Demand)>,
    ) -> impl Iterator<Item = (usize, (Self, Demand))> {
        let (closures, values): (Vec<_>, Vec<_>) =
            (parts.into_iter().enumerate()).partition(|(_, (part, _))| part.is_closure());
        values.into_iter().chain(closures)
    }

    fn is_closure(&self) -> bool {
        matches!(self, Self::Value(value) if matches!(value.kind, TypedExprKind::Fn(_)))
    }
}
