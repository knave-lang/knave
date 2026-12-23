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

    pub(super) fn generics(&self) -> &'a [GenericParam] {
        self.generics
    }

    pub(super) fn types(&self) -> impl Iterator<Item = &'a Type> + '_ {
        self.types.iter().copied()
    }
}
