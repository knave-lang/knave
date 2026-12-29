use rustc_hash::FxHashSet;

use super::SharedLifetimes;
use crate::types::{Parameterized, ResultRegions, TypedDefinition, TypedLambda, TypedProgram};

pub enum SignatureTies {
    Named(FxHashSet<usize>),
    Elided,
}

impl SignatureTies {
    pub fn of(program: &TypedProgram, definition: &TypedDefinition, lambda: &TypedLambda) -> Self {
        if !SharedLifetimes::new(program).is_named_by_function(definition, lambda) {
            return Self::Elided;
        }
        let regions = ResultRegions::of(&program.ownership.regions, lambda);
        Self::Named(lambda.positions_of(&regions.sharing()))
    }

    pub fn may_tie(&self, position: usize) -> bool {
        match self {
            Self::Named(positions) => positions.contains(&position),
            Self::Elided => true,
        }
    }
}
