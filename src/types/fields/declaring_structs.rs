use crate::core::{BindingId, FieldLabel};
use crate::types::declarations::TypeDeclarations;
use crate::types::structs::StructDefinition;

pub(in crate::types) struct DeclaringStructs<'s> {
    types: &'s TypeDeclarations,
    labels: &'s [&'s FieldLabel],
}

impl<'s> DeclaringStructs<'s> {
    pub(in crate::types) fn of(types: &'s TypeDeclarations, labels: &'s [&'s FieldLabel]) -> Self {
        Self { types, labels }
    }

    pub(in crate::types) fn seen(&self) -> Vec<BindingId> {
        self.declaring()
            .filter(|binding| !self.is_hidden(*binding))
            .collect()
    }

    pub(in crate::types) fn first_hidden(&self) -> Option<BindingId> {
        self.declaring()
            .filter(|binding| self.is_hidden(*binding))
            .min()
    }

    fn declaring(&self) -> impl Iterator<Item = BindingId> {
        (self.types.structs.iter())
            .filter(|(_, definition)| self.declares_every_field(definition))
            .map(|(binding, _)| binding)
    }

    fn declares_every_field(&self, definition: &StructDefinition) -> bool {
        (self.labels.iter()).all(|label| definition.field(&label.name).is_some())
    }

    fn is_hidden(&self, binding: BindingId) -> bool {
        (self.labels.iter()).any(|label| self.types.private_structs.hide(binding, label))
    }
}
