use super::enum_payloads::EnumPayloads;
use crate::core::BindingId;
use crate::types::{Collection, Scheme, StructDefinition, Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct TextTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> TextTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn structure_of(&self, ty: &Type) -> Option<(BindingId, &'p StructDefinition)> {
        self.program
            .declarations
            .types()
            .structs()
            .behind(ty)
            .map(|found| (found.binding, found.definition))
    }

    pub fn payloads(&self) -> EnumPayloads<'p> {
        EnumPayloads::new(self.program)
    }

    pub fn inline_scheme(&self, text: &str) -> Option<&'p Scheme> {
        self.program.template_borrows.inline_scheme(text)
    }

    pub fn map_key_of<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        let rust_types = self.program.declarations.types().rust_types();
        let [key, _] = arguments.as_slice() else {
            return None;
        };
        (rust_types.is_sorted_map(*binding) || rust_types.is_hash_map(*binding)).then_some(key)
    }

    pub fn collection_of(&self, ty: &Type) -> Option<Collection> {
        Collection::of(ty, self.program.declarations.types().rust_types())
    }
}
