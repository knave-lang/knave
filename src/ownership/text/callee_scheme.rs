use super::text_traits::TextTraits;
use crate::types::{GenericId, GenericParam, Type};

#[derive(Clone, Copy)]
pub struct CalleeScheme<'t> {
    declared: &'t Type,
    generics: &'t [GenericParam],
}

impl<'t> CalleeScheme<'t> {
    pub fn new(declared: &'t Type, generics: &'t [GenericParam]) -> Self {
        Self { declared, generics }
    }

    pub fn signature(&self) -> Option<(&'t [Type], &'t Type)> {
        match self.declared {
            Type::Function(_, parameters, result) => Some((parameters, result)),
            _ => None,
        }
    }

    pub fn generics_viewing_owned_text(&self, traits: TextTraits<'_>) -> Vec<GenericId> {
        self.generics
            .iter()
            .filter(|param| (param.bounds.iter()).any(|bound| !traits.meets_owned_with_view(bound)))
            .map(|param| param.id)
            .collect()
    }

    pub fn needs_owned_text(&self, generic: GenericId, traits: TextTraits<'_>) -> bool {
        self.generics
            .iter()
            .filter(|param| param.id == generic)
            .flat_map(|param| &param.bounds)
            .any(|bound| traits.owns_text_for(bound))
    }
}
