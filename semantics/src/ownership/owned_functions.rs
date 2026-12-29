use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Type, TypedLambda};

pub struct OwnedFunctions<'p> {
    stored: &'p FxHashSet<BindingId>,
}

impl<'p> OwnedFunctions<'p> {
    pub fn except(stored: &'p FxHashSet<BindingId>) -> Self {
        Self { stored }
    }

    pub fn passed_to(&self, function: &TypedLambda) -> impl Iterator<Item = BindingId> {
        function
            .params
            .iter()
            .filter(|param| matches!(param.ty, Type::Function(..)))
            .map(|param| param.binding)
            .filter(|binding| !self.stored.contains(binding))
    }
}
