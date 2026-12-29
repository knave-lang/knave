use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct BoundValues<'p> {
    lambda: &'p TypedLambda,
    by_binding: OnceCell<FxHashMap<BindingId, &'p TypedExpr>>,
}

impl<'p> BoundValues<'p> {
    pub fn within(lambda: &'p TypedLambda) -> Self {
        Self {
            lambda,
            by_binding: OnceCell::new(),
        }
    }

    pub fn value_of(&self, binding: BindingId) -> Option<&'p TypedExpr> {
        (self.by_binding.get_or_init(|| self.index()))
            .get(&binding)
            .copied()
    }

    pub fn lambda_of(&self, closure: &'p TypedExpr) -> Option<&'p TypedLambda> {
        match &closure.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            TypedExprKind::Leaf(TypedLeaf::Local(name)) => self.value_of(*name)?.lambda_value(),
            _ => None,
        }
    }

    fn index(&self) -> FxHashMap<BindingId, &'p TypedExpr> {
        (self.lambda.body.let_bindings())
            .map(|(binder, value)| (binder.binding, value))
            .collect()
    }
}
