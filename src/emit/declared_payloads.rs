use super::generic_positions::GenericPositions;
use crate::core::{BindingId, BindingKind, FieldLabel, VariantInfo};
use crate::types::{GenericParam, Type, TypedExpr, TypedProgram};

pub(super) struct DeclaredPayloads<'a> {
    generics: &'a [GenericParam],
    types: Vec<&'a Type>,
}

impl<'a> DeclaredPayloads<'a> {
    pub(super) fn of_struct(
        program: &'a TypedProgram,
        binding: BindingId,
        fields: &[(FieldLabel, TypedExpr)],
    ) -> Self {
        let definition = program
            .declarations
            .types()
            .structs()
            .get(binding)
            .expect("a constructed struct has a definition");
        let declared = fields.iter().map(|(label, _)| {
            definition
                .field(&label.name)
                .expect("the type stage checked each field label")
        });
        Self {
            generics: &definition.params,
            types: declared.collect(),
        }
    }

    pub(super) fn of_field(
        program: &'a TypedProgram,
        owner: &Type,
        label: &FieldLabel,
    ) -> Option<Self> {
        match owner {
            Type::Ref(_, held) | Type::Mut(_, held) => Self::of_field(program, held, label),
            Type::Named(binding, _) => {
                let definition = program.declarations.types().structs().get(*binding)?;
                Some(Self {
                    generics: &definition.params,
                    types: vec![definition.field(&label.name)?],
                })
            }
            _ => None,
        }
    }

    pub(super) fn of_variant(program: &'a TypedProgram, binding: BindingId) -> Self {
        let BindingKind::Variant(_, VariantInfo { owner, index, .. }) =
            program.bindings.get(binding).kind()
        else {
            unreachable!("a typed variant expression names a variant binding");
        };
        let definition = program
            .declarations
            .types()
            .enums()
            .get(owner)
            .expect("a reached enum has a definition");
        Self {
            generics: &definition.params,
            types: definition.variants[index].payload_types(),
        }
    }

    pub(super) fn are_generic(&self) -> bool {
        (self.types.iter()).all(|declared| matches!(declared, Type::Generic(_)))
    }

    pub(super) fn mention_a_generic(&self) -> bool {
        (self.generics.iter())
            .any(|generic| (self.types.iter()).any(|declared| declared.mentions(generic.id)))
    }

    pub(super) fn positions(&self) -> GenericPositions {
        GenericPositions::of_fields(self.generics, self.types())
    }

    pub(super) fn types(&self) -> impl Iterator<Item = &'a Type> + '_ {
        self.types.iter().copied()
    }
}
