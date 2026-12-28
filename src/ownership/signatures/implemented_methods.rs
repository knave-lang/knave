use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{ReceiverKind, TypedProgram};

pub struct ImplementedMethods<'a> {
    program: &'a TypedProgram,
    traits: FxHashMap<BindingId, BindingId>,
}

impl<'a> ImplementedMethods<'a> {
    pub fn new(program: &'a TypedProgram) -> Self {
        let traits = program
            .declarations
            .traits()
            .impls()
            .iter()
            .flat_map(|implementation| {
                implementation
                    .methods
                    .iter()
                    .map(|implemented| (implemented.binding, implementation.trait_binding))
            })
            .collect();
        Self { program, traits }
    }

    pub fn is_method(&self, definition: BindingId) -> bool {
        self.trait_of(definition).is_some()
    }

    pub fn receiver(&self, method: BindingId) -> Option<ReceiverKind> {
        let name = self.program.bindings.get(method).name();
        self.program
            .declared_trait_method(self.trait_of(method)?, name)?
            .receiver
    }

    pub(super) fn with_their_traits(&self) -> impl Iterator<Item = (BindingId, BindingId)> + '_ {
        let declared = self.program.declarations.traits().methods();
        declared
            .method_bindings()
            .chain(self.traits.keys().copied())
            .filter_map(|method| Some((method, self.trait_of(method)?)))
    }

    fn trait_of(&self, method: BindingId) -> Option<BindingId> {
        self.program
            .declarations
            .traits()
            .methods()
            .get(&method)
            .map(|info| info.trait_binding)
            .or_else(|| self.traits.get(&method).copied())
    }
}
