use super::Constructed;
use crate::core::{BindingId, BindingKind, VariantInfo};
use crate::types::fields::FieldOrder;
use crate::types::instantiation::{EmittedGenerics, TypeShape};
use crate::types::ty::{GenericParam, Type, Unborrowed};
use crate::types::typed::TypedProgram;

#[derive(Clone, Copy)]
pub(in crate::types::instantiation) struct AggregateTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> AggregateTypes<'p> {
    pub(in crate::types::instantiation) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(in crate::types::instantiation) fn structure(
        &self,
        new: &Constructed<'_>,
        fields: &[(&str, Type)],
    ) -> Type {
        let structs = self.program.declarations.types().structs();
        let Some(declared) = structs.get(new.binding) else {
            return TypeShape::of(new.checked).without_references();
        };
        let passed = fields
            .iter()
            .filter_map(|(name, passed)| Some((declared.field(name)?, passed)));
        Self::constructed(new, &declared.params, passed)
    }

    pub(in crate::types::instantiation) fn variant(
        &self,
        new: &Constructed<'_>,
        order: &FieldOrder,
        arguments: &[Type],
    ) -> Type {
        let enums = self.program.declarations.types().enums();
        let owner = self.variant_info(new.binding);
        let Some((info, declared)) = owner.and_then(|info| Some((info, enums.get(info.owner)?)))
        else {
            return TypeShape::of(new.checked).without_references();
        };
        let payload = declared.variants[info.index].payload_types();
        let written = arguments.iter().enumerate();
        let passed = written.filter_map(|(position, passed)| {
            Some((*payload.get(order.field_of(position))?, passed))
        });
        let owner = Constructed {
            binding: info.owner,
            ..*new
        };
        Self::constructed(&owner, &declared.params, passed)
    }

    pub(in crate::types::instantiation) fn fields_of(
        &self,
        structure: BindingId,
        matched: &Type,
    ) -> Vec<Type> {
        let structs = self.program.declarations.types().structs();
        let declared = structs.get(structure);
        let fields =
            declared.map(|declared| declared.instantiated_fields(&Self::arguments(matched)));
        let fields = fields.into_iter().flatten();
        fields.map(|(_, field)| field).collect()
    }

    pub(in crate::types::instantiation) fn payload_of(
        &self,
        variant: BindingId,
        matched: &Type,
    ) -> Vec<Type> {
        let enums = self.program.declarations.types().enums();
        let payload = self.variant_info(variant).and_then(|info| {
            let declared = enums.get(info.owner)?;
            declared.instantiated_payload(info.index, &Self::arguments(matched))
        });
        payload.unwrap_or_default()
    }

    fn arguments(matched: &Type) -> Vec<Type> {
        let arguments = Unborrowed::of(matched).parts().into_iter();
        arguments.cloned().collect()
    }

    fn constructed<'t>(
        new: &Constructed<'_>,
        params: &[GenericParam],
        passed: impl Iterator<Item = (&'t Type, &'t Type)>,
    ) -> Type {
        let params = params.iter().map(|param| Type::Generic(param.id));
        let declared = Type::Named(new.binding, params.collect());
        EmittedGenerics::filled_in(&declared, new.checked, passed)
    }

    fn variant_info(&self, variant: BindingId) -> Option<VariantInfo> {
        match self.program.bindings.get(variant).kind() {
            BindingKind::Variant(_, info) => Some(info),
            _ => None,
        }
    }
}
