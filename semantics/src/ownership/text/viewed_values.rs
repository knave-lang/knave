use rustc_hash::FxHashSet;

use crate::core::{BindingId, PrimitiveType};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub struct ViewedValues<'v> {
    parameters: &'v FxHashSet<BindingId>,
}

impl<'v> ViewedValues<'v> {
    pub fn new(parameters: &'v FxHashSet<BindingId>) -> Self {
        Self { parameters }
    }

    pub fn reads(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.parameters.contains(binding),
            TypedExprKind::Call(..) | TypedExprKind::Variant(..) => Self::is_a_view(&value.ty),
            TypedExprKind::Control(control) => {
                control.tails().into_iter().any(|tail| self.reads(tail))
            }
            _ => false,
        }
    }

    fn is_a_view(ty: &Type) -> bool {
        match ty {
            Type::Ref(_, inner) => Self::is_a_view(inner),
            Type::Named(_, arguments) => {
                matches!(arguments.as_slice(), [held] if held.without_written_lifetimes() == Type::str_ref())
            }
            text => *text == Type::Primitive(PrimitiveType::Str),
        }
    }
}
