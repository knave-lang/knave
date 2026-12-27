use super::user_rust::UserRust;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::types::{DefinitionTable, TypedExpr, TypedProgram};

pub(super) struct KnownFunctions<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    aliases: &'p LetAliases<'p>,
}

impl<'p> KnownFunctions<'p> {
    pub(super) fn new(
        program: &'p TypedProgram,
        definitions: &'p DefinitionTable<'p>,
        aliases: &'p LetAliases<'p>,
    ) -> Self {
        Self {
            program,
            definitions,
            aliases,
        }
    }

    pub(super) fn resolve(&self, function: &'p TypedExpr) -> &'p TypedExpr {
        self.aliases.resolve(function)
    }

    pub(super) fn include(&self, function: &TypedExpr, name: BindingId) -> bool {
        let methods = self.program.declarations.traits().methods();
        match methods.trait_defining(name) {
            Some(trait_binding) => !self.user_rust().names_trait(trait_binding),
            None => !self.user_rust().defines_template(function) && self.bounds_are_known(name),
        }
    }

    fn bounds_are_known(&self, function: BindingId) -> bool {
        let Some(definition) = self.definitions.definition(function) else {
            return false;
        };
        !(definition.scheme.params.iter())
            .flat_map(|param| &param.bounds)
            .any(|bound| self.user_rust().names_trait(bound.binding))
    }

    fn user_rust(&self) -> UserRust<'p> {
        UserRust::of(self.program)
    }
}
