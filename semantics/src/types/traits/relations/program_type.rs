use crate::core::{BindingId, DefinitionForm, TypeExpr, TypeExprKind};
use crate::source::Span;
use crate::types::declarations::TypeDeclarations;

pub(in crate::types) struct ProgramType<'e> {
    written: &'e TypeExpr,
    binding: BindingId,
    form: DefinitionForm,
    derives: &'e [&'static str],
}

impl<'e> ProgramType<'e> {
    pub(in crate::types) fn first_without_derive(
        written: &'e TypeExpr,
        types: &'e TypeDeclarations,
        derive_name: &str,
    ) -> Option<Self> {
        Self::of(written, types)
            .filter(|named| !named.derives.contains(&derive_name))
            .or_else(|| {
                let mut parts = written.parts().into_iter();
                parts.find_map(|part| Self::first_without_derive(part, types, derive_name))
            })
    }

    fn of(written: &'e TypeExpr, types: &'e TypeDeclarations) -> Option<Self> {
        let TypeExprKind::Named(binding, _) = written.kind() else {
            return None;
        };
        let (form, derives) = Self::declared_derives(*binding, types)?;
        Some(Self {
            written,
            binding: *binding,
            form,
            derives,
        })
    }

    fn declared_derives(
        binding: BindingId,
        types: &TypeDeclarations,
    ) -> Option<(DefinitionForm, &[&'static str])> {
        if let Some(definition) = types.structs.get(binding) {
            return Some((DefinitionForm::Struct, &definition.derives));
        }
        let definition = types.enums.get(binding)?;
        (definition.rust.is_none()).then_some((DefinitionForm::Enum, &definition.derives))
    }

    pub(in crate::types) fn binding(&self) -> BindingId {
        self.binding
    }

    pub(in crate::types) fn form(&self) -> DefinitionForm {
        self.form
    }

    pub(in crate::types) fn span(&self) -> Span {
        self.written.span()
    }

    pub(in crate::types) fn is_all_of(&self, implementor: &TypeExpr) -> bool {
        std::ptr::eq(self.written, implementor)
    }
}
