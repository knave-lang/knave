use rustc_hash::FxHashMap;

use super::ty::Type;
use super::typed::TypedProgram;
use crate::core::BindingId;

pub struct GenericSignatures {
    signatures: FxHashMap<BindingId, Type>,
}

impl GenericSignatures {
    pub fn of(program: &TypedProgram) -> Self {
        let signatures = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| !definition.scheme.params.is_empty())
            .map(|definition| (definition.binding, definition.scheme.body.clone()))
            .collect();
        Self { signatures }
    }

    pub fn get(&self, function: BindingId) -> Option<&Type> {
        self.signatures.get(&function)
    }
}
