use crate::core::BindingId;
use crate::types::declarations::StructDefinition;
use crate::types::obligations::Implementor;
use crate::types::ty::{GenericParam, Scheme, Type};

pub(in crate::types) struct FieldImplementor {
    owner: BindingId,
    params: Vec<GenericParam>,
    read: Type,
}

impl FieldImplementor {
    pub(in crate::types) fn new(
        owner: BindingId,
        definition: &StructDefinition,
        read: Type,
    ) -> Self {
        Self {
            owner,
            params: definition.params.clone(),
            read,
        }
    }

    pub(in crate::types) fn owner(&self) -> BindingId {
        self.owner
    }

    pub(in crate::types) fn into_row(self) -> Implementor {
        let arguments = (self.params.iter())
            .map(|param| Type::Generic(param.id))
            .collect();
        Implementor {
            scheme: Scheme {
                lifetimes: Vec::new(),
                params: self.params,
                body: Type::Named(self.owner, arguments),
            },
            argument: Some(self.read),
        }
    }
}
