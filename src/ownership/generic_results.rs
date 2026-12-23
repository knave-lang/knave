use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Type, TypedProgram};

pub struct GenericResults;

impl GenericResults {
    pub fn in_program(program: &TypedProgram) -> FxHashSet<BindingId> {
        program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter(|definition| Self::is_generic(&definition.scheme.body))
            .map(|definition| definition.binding)
            .collect()
    }

    fn is_generic(function: &Type) -> bool {
        matches!(function, Type::Function(_, _, result) if matches!(**result, Type::Generic(_)))
    }
}
