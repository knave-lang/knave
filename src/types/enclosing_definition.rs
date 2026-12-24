use rustc_hash::FxHashSet;

use super::passing::ParameterNames;
use super::ty::Scheme;
use crate::core::BindingId;

pub(super) struct EnclosingDefinition {
    binding: BindingId,
    parameter_names: FxHashSet<String>,
}

impl EnclosingDefinition {
    pub(super) fn new(binding: BindingId, scheme: &Scheme) -> Self {
        let parameter_names = scheme
            .params
            .iter()
            .map(|param| param.name.to_string())
            .collect();
        Self {
            binding,
            parameter_names,
        }
    }

    pub(super) fn binding(&self) -> BindingId {
        self.binding
    }

    pub(super) fn free_names(&self) -> impl Iterator<Item = String> + use<'_> {
        (0..)
            .map(ParameterNames::at)
            .filter(|name| !self.parameter_names.contains(name))
    }
}
