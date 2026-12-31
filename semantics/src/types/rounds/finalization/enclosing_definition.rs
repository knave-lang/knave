use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::passing::ParameterNames;
use crate::types::ty::Scheme;

pub(in crate::types) struct EnclosingDefinition {
    binding: BindingId,
    parameter_names: FxHashSet<String>,
}

impl EnclosingDefinition {
    pub(in crate::types) fn new(binding: BindingId, scheme: &Scheme) -> Self {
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

    pub(in crate::types) fn binding(&self) -> BindingId {
        self.binding
    }

    pub(in crate::types) fn free_names(&self) -> impl Iterator<Item = String> + use<'_> {
        (0..)
            .map(ParameterNames::at)
            .filter(|name| !self.parameter_names.contains(name))
    }
}
