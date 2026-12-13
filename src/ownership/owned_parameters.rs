use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{TypedBinder, TypedExpr, TypedLambda};

#[derive(Default)]
pub struct OwnedParameters(FxHashSet<BindingId>);

impl OwnedParameters {
    pub fn of(function: &TypedLambda) -> Self {
        Self::matching(function, |_| true)
    }

    pub fn written(function: &TypedLambda) -> Self {
        Self::matching(function, |parameter| parameter.annotated)
    }

    fn matching(function: &TypedLambda, kept: impl Fn(&TypedBinder) -> bool) -> Self {
        let owned = function
            .params
            .iter()
            .filter(|parameter| !parameter.ty.is_reference() && kept(parameter))
            .map(|parameter| parameter.binding)
            .collect();
        Self(owned)
    }

    pub fn binds(&self, binding: BindingId) -> bool {
        self.0.contains(&binding)
    }

    pub fn hold(&self, value: &TypedExpr) -> bool {
        value
            .place_root()
            .is_some_and(|root| self.0.contains(&root))
    }
}
