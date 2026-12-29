use rustc_hash::FxHashSet;

use crate::core::BindingId;

pub enum ParameterRule {
    WholeProgram,
    PerFunction { settled: FxHashSet<BindingId> },
}

impl ParameterRule {
    pub fn settles(&self, parameter: BindingId) -> bool {
        match self {
            Self::WholeProgram => false,
            Self::PerFunction { settled } => settled.contains(&parameter),
        }
    }

    pub fn is_per_function(&self) -> bool {
        matches!(self, Self::PerFunction { .. })
    }
}
