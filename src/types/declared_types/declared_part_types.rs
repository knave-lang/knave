use crate::core::BindingId;
use crate::types::declarations::TypeDeclarations;
use crate::types::structs::StructDefinition;
use crate::types::ty::Type;

pub(in crate::types) struct DeclaredPartTypes<'a> {
    types: &'a TypeDeclarations,
}

impl<'a> DeclaredPartTypes<'a> {
    pub(in crate::types) fn new(types: &'a TypeDeclarations) -> Self {
        Self { types }
    }

    pub(in crate::types) fn of_fields(&self, structure: BindingId) -> Vec<&'a Type> {
        let definition = self.types.structs.get(structure);
        definition.map_or_else(Vec::new, StructDefinition::field_types)
    }

    pub(in crate::types) fn of_payload(&self, owner: BindingId, variant: usize) -> Vec<&'a Type> {
        let definition = self.types.enums.get(owner);
        definition.map_or_else(Vec::new, |definition| {
            definition.variants[variant].payload_types()
        })
    }
}
