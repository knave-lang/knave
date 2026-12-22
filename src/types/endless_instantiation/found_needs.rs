use std::rc::Rc;

use super::{Need, PassedType, TypeShape};
use crate::source::Span;
use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub(super) struct FoundNeeds {
    needs: Vec<Need>,
}

impl FoundNeeds {
    pub(super) fn into_needs(self) -> Vec<Need> {
        self.needs
    }

    pub(super) fn add_call(&mut self, call: &PassedCall<'_>, site: Span) -> Option<usize> {
        let arguments = call.arguments.iter();
        let argument_sites = arguments.map(|argument| argument.value.span).collect();
        Some(self.push(Need::of(call.callee, site, argument_sites)?))
    }

    pub(super) fn add_named_function(&mut self, value: &TypedExpr) -> Option<usize> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_)) => self.add_leaf(value),
            _ => None,
        }
    }

    pub(super) fn add_leaf(&mut self, leaf: &TypedExpr) -> Option<usize> {
        let need = self.add(leaf);
        self.give_type(need, TypeShape::of(&leaf.ty).without_nested_references());
        need
    }

    pub(super) fn add(&mut self, used: &TypedExpr) -> Option<usize> {
        Some(self.push(Need::of(used, used.span, Rc::default())?))
    }

    fn push(&mut self, need: Need) -> usize {
        self.needs.push(need);
        self.needs.len() - 1
    }

    pub(super) fn finish_named_functions(&mut self, passed: &[PassedType], called: &Type) {
        let parameters = called.parameters().unwrap_or_default();
        for (passed, parameter) in passed.iter().zip(parameters) {
            if let PassedType::OfUnfinishedNeed(need) = passed {
                self.give_type(Some(*need), parameter.clone());
            }
        }
    }

    pub(super) fn give_type(&mut self, position: Option<usize>, ty: Type) {
        if let Some(position) = position {
            self.needs[position].give_type(ty);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FoundNeeds;
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};
    use crate::types::ty::Type;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

    #[test]
    fn a_leaf_is_needed_at_a_type_without_nested_references() {
        let lent = Type::shared(Type::unit());
        let leaf = TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Global(BindingId::from_index(0))),
            ty: Type::shared(lent.clone()),
            span: Span::new(SourceId::new(0), 0..0),
        };
        let mut found = FoundNeeds::default();
        found.add_leaf(&leaf);
        let needs = found.into_needs();
        assert_eq!(needs[0].ty(), &lent);
    }
}
