use super::certainty::Certainty;
use super::generic_callees::GenericCallees;
use crate::core::Literal;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct TypeAnchor<'a> {
    callees: &'a GenericCallees<'a>,
}

impl<'a> TypeAnchor<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self { callees }
    }

    pub(super) fn certainties(&self, values: &[&TypedExpr]) -> Vec<Certainty> {
        values.iter().map(|value| self.certainty(value)).collect()
    }

    pub(super) fn certainty(&self, value: &TypedExpr) -> Certainty {
        if self.fixes_no_type(value) {
            return Certainty::Unfixed;
        }
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_) | TypedLeaf::Global(_, _)) => Certainty::Name,
            TypedExprKind::Fn(_) => Certainty::Closure,
            TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Number(_))) => Certainty::Literal,
            _ => Certainty::Expression,
        }
    }

    fn fixes_no_type(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.callees.positions_of(*binding).is_some()
            }
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => matches!(value.ty, Type::Function(..)),
            TypedExprKind::Variant(_, payloads, _) => payloads.is_empty(),
            _ => false,
        }
    }
}
