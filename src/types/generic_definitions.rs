use rustc_hash::FxHashMap;

use super::program_definitions::ProgramDefinitions;
use super::ty::GenericId;
use super::typed::TypedProgram;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct GenericDefinitions {
    by_generic: FxHashMap<GenericId, BindingId>,
}

impl GenericDefinitions {
    pub(super) fn of_reached(program: &TypedProgram) -> Self {
        let by_generic = (ProgramDefinitions::new(program).reached()).flat_map(|definition| {
            let params = definition.scheme.params.iter();
            params.map(|param| (param.id, definition.binding))
        });
        Self {
            by_generic: by_generic.collect(),
        }
    }

    pub(super) fn definition_over(&self, generic: GenericId) -> Option<BindingId> {
        self.by_generic.get(&generic).copied()
    }
}
