use crate::core::{BindingId, ModuleId};
use crate::types::{
    ChangingFieldTrait, FieldGetterName, FieldTraits, GenericId, TypedDefinition, TypedProgram,
};

pub(super) struct FieldTraitPath<'a> {
    program: &'a TypedProgram,
}

impl<'a> FieldTraitPath<'a> {
    const CRATE_ROOT: &'static str = "crate::";
    const UNUSED_MODULE_INDEX: usize = u32::MAX as usize;

    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn outside_every_module() -> ModuleId {
        ModuleId::new(Self::UNUSED_MODULE_INDEX)
    }

    pub(super) fn of(&self, field_trait: BindingId, from: ModuleId) -> Option<String> {
        let name = &self
            .program
            .declarations
            .traits()
            .table()
            .get(field_trait)?
            .path;
        let root = if from == self.program.entry {
            ""
        } else {
            Self::CRATE_ROOT
        };
        Some(format!("{root}{}::{name}", FieldTraits::MODULE))
    }

    pub(super) fn bound(
        &self,
        field_trait: BindingId,
        owner: GenericId,
        from: ModuleId,
    ) -> Option<String> {
        let path = self.of(field_trait, from)?;
        let changes = self.field_traits().changes(owner, field_trait);
        Some(if changes {
            ChangingFieldTrait::path_beside(&path)
        } else {
            path
        })
    }

    pub(super) fn changing_getter(&self, field: &str, from: ModuleId) -> Option<String> {
        let path = self.of(self.field_traits().bindings().trait_of(field)?, from)?;
        Some(format!(
            "{}::{}",
            ChangingFieldTrait::path_beside(&path),
            ChangingFieldTrait::getter_of(field)
        ))
    }

    pub(super) fn getter(&self, field: &str, from: ModuleId) -> Option<String> {
        let path = self.of(self.field_traits().bindings().trait_of(field)?, from)?;
        Some(format!("{path}::{}", FieldGetterName::of(field)))
    }

    pub(super) fn visibility(&self) -> &'static str {
        let elsewhere =
            (self.program.modules.iter()).filter(|module| module.id != self.program.entry);
        let mut readers = elsewhere.flat_map(|module| &module.definitions);
        if readers.any(|definition| self.names_field_trait(definition)) {
            "pub "
        } else {
            ""
        }
    }

    fn names_field_trait(&self, definition: &TypedDefinition) -> bool {
        let field_traits = self.field_traits();
        let mut bounds = (definition.scheme.params.iter()).flat_map(|param| &param.bounds);
        bounds.any(|bound| field_traits.bindings().is_field_bound(bound))
    }

    fn field_traits(&self) -> &'a FieldTraits {
        (self.program.declarations.traits().rust_paths()).field_traits()
    }
}
