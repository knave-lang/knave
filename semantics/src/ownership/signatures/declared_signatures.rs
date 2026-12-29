use super::declared_signature::DeclaredSignature;
use crate::core::BindingId;
use crate::types::{DefinitionLookup, TypedProgram};

pub struct DeclaredSignatures<'r, 'a> {
    program: &'a TypedProgram,
    definitions: &'r dyn DefinitionLookup<'a>,
}

impl<'r, 'a> DeclaredSignatures<'r, 'a> {
    pub fn new(program: &'a TypedProgram, definitions: &'r dyn DefinitionLookup<'a>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub fn in_trait(
        &self,
        trait_binding: BindingId,
        method: BindingId,
    ) -> Option<DeclaredSignature<'a>> {
        let name = self.program.bindings.get(method).name();
        let declared = self.program.declared_trait_method(trait_binding, name)?;
        let definition = self.definitions.definition(declared.declaration())?;
        DeclaredSignature::of(&definition.scheme)
    }
}
