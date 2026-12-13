use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{TypedExpr, TypedLambda};

#[derive(Default)]
pub struct OwnedParameters(FxHashSet<BindingId>);

impl OwnedParameters {
    pub fn of(function: &TypedLambda) -> Self {
        let owned = function
            .params
            .iter()
            .filter(|parameter| !parameter.ty.is_reference())
            .map(|parameter| parameter.binding)
            .collect();
        Self(owned)
    }

    pub fn hold(&self, value: &TypedExpr) -> bool {
        value
            .place_root()
            .is_some_and(|root| self.0.contains(&root))
    }
}
