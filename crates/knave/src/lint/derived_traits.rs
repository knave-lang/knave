use crate::core::{BindingId, StructDerives};
use crate::types::TypedProgram;

pub struct DerivedTraits<'t> {
    typed: &'t TypedProgram,
}

impl<'t> DerivedTraits<'t> {
    pub fn new(typed: &'t TypedProgram) -> Self {
        Self { typed }
    }

    pub fn of(&self, target: BindingId) -> &'t [BindingId] {
        self.definition(target)
            .map(|(_, derived)| derived)
            .unwrap_or_default()
    }

    pub fn is_copy(&self, target: BindingId) -> bool {
        self.definition(target)
            .is_some_and(|(rust_derives, _)| rust_derives.contains(&StructDerives::COPY))
    }

    fn definition(&self, target: BindingId) -> Option<(&'t [&'static str], &'t [BindingId])> {
        let types = self.typed.declarations.types();
        if let Some(definition) = types.structs().get(target) {
            return Some((&definition.derives, &definition.derived_traits));
        }
        let definition = types.enums().get(target)?;
        Some((&definition.derives, &definition.derived_traits))
    }
}
