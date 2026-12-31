use crate::core::BindingId;
use crate::types::declarations::TypeDeclarations;
use crate::types::enums::EnumDefinition;
use crate::types::structs::StructDefinition;
use crate::types::ty::Type;

pub(super) struct FieldTypes<'d> {
    declared: &'d TypeDeclarations,
}

impl<'d> FieldTypes<'d> {
    pub(super) fn new(declared: &'d TypeDeclarations) -> Self {
        Self { declared }
    }

    pub(super) fn of(&self, holder: BindingId) -> Vec<&'d Type> {
        let structure = self.declared.structs().get(holder).into_iter();
        let enumeration = self.declared.enums().get(holder).into_iter();
        let fields = structure.flat_map(StructDefinition::field_types);
        let payloads = enumeration.flat_map(EnumDefinition::payload_types);
        fields.chain(payloads).collect()
    }
}
