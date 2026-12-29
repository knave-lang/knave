use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::GenericId;
use crate::types::typed::TypedProgram;

#[derive(Default)]
pub(in crate::types) struct GenericDefinitions {
    by_generic: FxHashMap<GenericId, BindingId>,
}

impl GenericDefinitions {
    pub(in crate::types) fn of_reached(program: &TypedProgram) -> Self {
        let by_generic = (ProgramDefinitions::new(program).reached()).flat_map(|definition| {
            let params = definition.scheme.params.iter();
            params.map(|param| (param.id, definition.binding))
        });
        Self {
            by_generic: by_generic.collect(),
        }
    }

    pub(in crate::types) fn definition_over(&self, generic: GenericId) -> Option<BindingId> {
        self.by_generic.get(&generic).copied()
    }
}
