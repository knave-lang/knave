use rustc_hash::FxHashSet;

use super::signatures::SharedLifetimes;
use crate::types::{ResultRegions, TypedDefinition, TypedLambda, TypedProgram};

pub enum SignatureTies {
    Named(FxHashSet<usize>),
    Elided,
}

impl SignatureTies {
    pub fn of(program: &TypedProgram, definition: &TypedDefinition, lambda: &TypedLambda) -> Self {
        if !SharedLifetimes::new(program).is_named_by_function(definition, lambda) {
            return Self::Elided;
        }
        Self::Named(ResultRegions::of(&program.ownership.regions, lambda).sharing_positions())
    }

    pub fn are_named(&self) -> bool {
        matches!(self, Self::Named(_))
    }
}
