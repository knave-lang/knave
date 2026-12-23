use super::field_copies::FieldCopies;
use super::typed::{TypedDefinition, TypedModule};

pub struct JudgedDefinitions<'c> {
    copies: &'c FieldCopies,
}

impl<'c> JudgedDefinitions<'c> {
    pub fn new(copies: &'c FieldCopies) -> Self {
        Self { copies }
    }

    pub fn of<'d>(
        self,
        modules: impl IntoIterator<Item = &'d TypedModule>,
    ) -> impl Iterator<Item = &'d TypedDefinition> {
        (modules.into_iter().flat_map(|module| &module.definitions))
            .filter(move |definition| !self.copies.replaces(definition.binding))
    }
}
