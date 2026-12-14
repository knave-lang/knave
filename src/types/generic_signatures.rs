use rustc_hash::FxHashMap;

use super::ty::Type;
use super::typed::TypedProgram;
use crate::core::BindingId;

pub struct GenericSignatures {
    signatures: FxHashMap<BindingId, Type>,
}

impl GenericSignatures {
    pub fn of(program: &TypedProgram, parameters: &FxHashMap<BindingId, Vec<Type>>) -> Self {
        let signatures = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter(|definition| !definition.scheme.params.is_empty())
            .map(|definition| {
                let signature = &definition.scheme.body;
                let parameters = parameters.get(&definition.binding);
                (
                    definition.binding,
                    Self::with_parameters(signature, parameters),
                )
            })
            .collect();
        Self { signatures }
    }

    pub fn get(&self, function: BindingId) -> Option<&Type> {
        self.signatures.get(&function)
    }

    fn with_parameters(signature: &Type, parameters: Option<&Vec<Type>>) -> Type {
        match (signature, parameters) {
            (Type::Function(kind, _, result), Some(parameters)) => {
                Type::Function(*kind, parameters.clone(), result.clone())
            }
            _ => signature.clone(),
        }
    }
}
