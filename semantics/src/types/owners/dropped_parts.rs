use super::dropped_part::DroppedPart;
use crate::core::RustDrop;
use crate::types::{EnumDefinition, StructDefinition, Type, TypeDeclarations};

pub struct DroppedParts<'p> {
    types: &'p TypeDeclarations,
}

impl<'p> DroppedParts<'p> {
    pub fn new(types: &'p TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn of(&self, ty: &Type) -> Option<Vec<DroppedPart>> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        if let Some(definition) = self.types.structs().get(*binding) {
            return Some(Self::fields(definition, arguments));
        }
        let rust_type = self.types.rust_types().get(*binding);
        if rust_type.is_some_and(|rust_type| rust_type.drop == RustDrop::Unstated) {
            return None;
        }
        match self.types.enums().get(*binding) {
            Some(definition) => Self::payloads(definition, arguments),
            None => rust_type.map(|_| arguments.iter().map(DroppedPart::argument).collect()),
        }
    }

    fn fields(definition: &StructDefinition, arguments: &[Type]) -> Vec<DroppedPart> {
        let instantiated = definition.instantiated_fields(arguments).into_iter();
        (definition.fields.iter().zip(instantiated))
            .map(|((_, declared), (_, field))| DroppedPart::declared_as(declared, field))
            .collect()
    }

    fn payloads(definition: &EnumDefinition, arguments: &[Type]) -> Option<Vec<DroppedPart>> {
        let instantiated: Option<Vec<Vec<Type>>> = (0..definition.variants.len())
            .map(|variant| definition.instantiated_payload(variant, arguments))
            .collect();
        let parts = (definition.payload_types().zip(instantiated?.concat()))
            .map(|(declared, payload)| DroppedPart::declared_as(declared, payload))
            .collect();
        Some(parts)
    }
}
