use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{ClosureKind, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub struct ClosuresCalledOnce {
    bindings: FxHashSet<BindingId>,
}

impl ClosuresCalledOnce {
    pub fn bind(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if self.include(value) || Self::is_once_type(&binder.ty) {
            self.bindings.insert(binder.binding);
        }
    }

    pub fn include(&self, callee: &TypedExpr) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.bindings.contains(binding) => {
                true
            }
            TypedExprKind::Fn(closure) => closure.kind == ClosureKind::FnOnce,
            _ => Self::is_once_type(&callee.ty),
        }
    }

    fn is_once_type(ty: &Type) -> bool {
        matches!(ty, Type::Function(ClosureKind::FnOnce, _, _))
    }
}
