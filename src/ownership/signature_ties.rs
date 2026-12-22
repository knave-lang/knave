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
        let sharing = ResultRegions::of(&program.ownership.regions, lambda).sharing();
        Self::Named(
            (lambda.params.iter().enumerate())
                .filter(|(_, parameter)| sharing.contains(&parameter.binding))
                .map(|(position, _)| position)
                .collect(),
        )
    }

    pub fn are_named(&self) -> bool {
        matches!(self, Self::Named(_))
    }

    pub fn include(&self, position: usize) -> bool {
        match self {
            Self::Named(positions) => positions.contains(&position),
            Self::Elided => true,
        }
    }
}
