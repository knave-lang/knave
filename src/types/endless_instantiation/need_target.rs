use std::rc::Rc;

use crate::core::{BindingId, RustTemplate};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone)]
pub(super) enum NeedTarget {
    Definition(BindingId),
    Template(Rc<RustTemplate>),
    Trait(BindingId),
}

impl NeedTarget {
    pub(super) fn named_by(expr: &TypedExpr) -> Option<Self> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => Some(Self::Definition(*binding)),
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                Some(Self::Template(Rc::clone(template)))
            }
            TypedExprKind::TraitObject(_, trait_binding) => Some(Self::Trait(*trait_binding)),
            _ => None,
        }
    }

    pub(super) fn definition(&self) -> Option<BindingId> {
        match self {
            Self::Definition(binding) => Some(*binding),
            Self::Template(_) | Self::Trait(_) => None,
        }
    }
}
