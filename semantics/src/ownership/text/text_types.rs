use super::enum_payloads::EnumPayloads;
use super::slot_owner::SlotOwner;
use crate::core::BindingId;
use crate::types::{MapType, Scheme, StructDefinition, TextViews, Type, TypedProgram};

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

    pub fn fields_of(&self, binding: BindingId, arguments: &[Type]) -> Vec<(SlotOwner, Type)> {
        match self.structure_of(&Type::Named(binding, Vec::new())) {
            Some((_, structure)) => (structure.instantiated_fields(arguments).into_iter())
                .map(|(name, ty)| (SlotOwner::Field(binding, name), ty))
                .collect(),
            None => self.payloads_of(binding),
        }
    }

    fn payloads_of(&self, enumeration: BindingId) -> Vec<(SlotOwner, Type)> {
        (self.payloads().enumeration(enumeration).into_iter())
            .flat_map(|definition| &definition.variants)
            .flat_map(|case| {
                (case.payload_types().into_iter().enumerate()).map(move |(field, ty)| {
                    let label = EnumPayloads::label(case, field);
                    (SlotOwner::Field(enumeration, label), ty.clone())
                })
            })
            .collect()
    }

    pub fn payloads(&self) -> EnumPayloads<'p> {
        EnumPayloads::new(self.program)
    }

    pub fn inline_scheme(&self, text: &str) -> Option<&'p Scheme> {
        self.program.templates.borrows.inline().scheme(text)
    }

    pub fn map_key_of<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        let rust_types = self.program.declarations.types().rust_types();
        MapType::of(ty, rust_types).map(|map| map.key())
    }

    pub fn text_views(&self) -> &'p TextViews {
        self.program.declarations.types().text_views()
    }
}
