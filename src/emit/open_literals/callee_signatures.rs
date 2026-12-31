use std::rc::Rc;

use crate::emit::generic_callees::GenericCallees;
use crate::emit::generic_positions::GenericPositions;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CalleeSignatures<'a> {
    callees: &'a GenericCallees<'a>,
}

impl<'a> CalleeSignatures<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self { callees }
    }

    pub(super) fn generic_positions(&self, callee: &TypedExpr) -> Option<Rc<GenericPositions>> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.callees.positions_of(*binding)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                GenericPositions::of_template(&template.type_expr).map(Rc::new)
            }
            _ => None,
        }
    }

    pub(super) fn declares_its_types(&self, callee: &TypedExpr) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                (self.callees.plan().definition(*binding))
                    .is_some_and(|definition| definition.template_with_a_type_left_out().is_none())
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => template.has_written_type(),
            _ => false,
        }
    }

    pub(super) fn is_a_definition_without_generics(&self, callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding, _))
            if self.callees.positions_of(binding).is_none())
            && self.declares_its_types(callee)
    }
}
