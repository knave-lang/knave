use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{GenericId, TypedProgram};

pub struct MethodDefinitions {
    bindings: FxHashSet<BindingId>,
}

impl MethodDefinitions {
    pub fn of(program: &TypedProgram) -> Self {
        let traits = program.declarations.traits();
        let implemented = (traits.impls().iter())
            .flat_map(|implementation| &implementation.methods)
            .map(|method| method.binding);
        let defaults = (traits.definitions().iter())
            .flat_map(|definition| &definition.methods)
            .filter_map(|method| method.default);
        Self {
            bindings: implemented.chain(defaults).collect(),
        }
    }

    pub fn contains(&self, definition: BindingId) -> bool {
        self.bindings.contains(&definition)
    }

    pub fn type_parameters(&self, program: &TypedProgram) -> FxHashSet<GenericId> {
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| self.contains(definition.binding))
            .flat_map(|method| &method.scheme.params)
            .map(|parameter| parameter.id)
            .collect()
    }
}
