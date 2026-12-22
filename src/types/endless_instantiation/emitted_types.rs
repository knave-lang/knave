use super::{EmittedCalls, EmittedGenerics, Implementations, TypeShape};
use crate::core::{BindingId, BindingKind, VariantInfo};
use crate::types::fields::FieldOrder;
use crate::types::lent_places::LentPlaces;
use crate::types::ty::{GenericParam, Type};
use crate::types::typed::{TypedPattern, TypedPatternKind, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct EmittedTypes<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

pub(super) struct Constructed<'e> {
    pub(super) binding: BindingId,
    pub(super) checked: &'e Type,
}

impl<'p> EmittedTypes<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(super) fn places(&self) -> LentPlaces<'p> {
        LentPlaces::new(self.program)
    }

    pub(super) fn calls(&self) -> EmittedCalls<'p> {
        EmittedCalls::new(self.program, self.implementations)
    }

    pub(super) fn structure(&self, new: &Constructed<'_>, fields: &[(&str, Type)]) -> Type {
        let structs = self.program.declarations.types().structs();
        let Some(declared) = structs.get(new.binding) else {
            return TypeShape::of(new.checked).without_references();
        };
        let passed = fields
            .iter()
            .filter_map(|(name, passed)| Some((declared.field(name)?, passed)));
        Self::constructed(new, &declared.params, passed)
    }

    pub(super) fn variant(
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

    pub(super) fn matched_parts(&self, pattern: &TypedPattern, matched: &Type) -> Vec<Type> {
        let Type::Named(_, arguments) = matched else {
            return Vec::new();
        };
        let types = self.program.declarations.types();
        match &pattern.kind {
            TypedPatternKind::Struct(binding, _) => {
                let declared = types.structs().get(*binding);
                let fields = declared.map(|declared| declared.instantiated_fields(arguments));
                let fields = fields.unwrap_or_default().into_iter();
                fields.map(|(_, field)| field).collect()
            }
            TypedPatternKind::Variant(binding, _) => self
                .variant_info(*binding)
                .and_then(|info| {
                    let declared = types.enums().get(info.owner)?;
                    declared.instantiated_payload(info.index, arguments)
                })
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn constructed<'t>(
        new: &Constructed<'_>,
        params: &[GenericParam],
        passed: impl Iterator<Item = (&'t Type, &'t Type)>,
    ) -> Type {
        let params = params.iter().map(|param| Type::Generic(param.id));
        let declared = Type::Named(new.binding, params.collect());
        let mut generics = EmittedGenerics::default();
        for (field, passed) in passed {
            generics.pass(field, passed);
        }
        generics.settle(&declared, new.checked);
        generics.fill(&declared)
    }

    fn variant_info(&self, variant: BindingId) -> Option<VariantInfo> {
        match self.program.bindings.get(variant).kind() {
            BindingKind::Variant(_, info) => Some(info),
            _ => None,
        }
    }
}
