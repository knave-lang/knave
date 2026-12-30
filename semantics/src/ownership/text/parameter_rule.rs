use rustc_hash::FxHashSet;

use super::parameters::settled_parameters::SettledParameters;
use crate::core::BindingId;

pub enum ParameterRule {
    WholeProgram,
    PerFunction { settled: FxHashSet<BindingId> },
    Settled(SettledParameters),
}

impl ParameterRule {
    pub fn settles(&self, parameter: BindingId) -> bool {
        match self {
            Self::WholeProgram | Self::Settled(_) => false,
            Self::PerFunction { settled } => settled.contains(&parameter),
        }
    }

    pub fn lends(&self, parameter: BindingId) -> bool {
        matches!(self, Self::Settled(settled) if settled.lends(parameter))
    }

    pub fn views(&self, parameter: BindingId) -> bool {
        matches!(self, Self::Settled(settled) if settled.views(parameter))
    }

    pub fn hands_a_reference(&self, parameter: BindingId) -> bool {
        self.is_per_function() || self.lends(parameter) || self.views(parameter)
    }

    pub fn is_per_function(&self) -> bool {
        matches!(self, Self::PerFunction { .. })
    }
}
