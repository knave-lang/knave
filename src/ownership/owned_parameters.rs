use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::{TypedExpr, TypedLambda};

#[derive(Default)]
pub struct OwnedParameters(FxHashMap<BindingId, Span>);

impl OwnedParameters {
    pub fn of(function: &TypedLambda) -> Self {
        let owned = function
            .params
            .iter()
            .filter(|parameter| !parameter.ty.is_reference())
            .map(|parameter| (parameter.binding, parameter.span))
            .collect();
        Self(owned)
    }

    pub fn hold(&self, value: &TypedExpr) -> bool {
        self.binder_of(value).is_some()
    }

    pub fn binder_of(&self, value: &TypedExpr) -> Option<Span> {
        self.0.get(&value.place_root()?).copied()
    }
}
