use crate::ownership::text::text_traits::TextTraits;
use crate::types::{Bound, GenericId, GenericParam, Type};

#[derive(Clone, Copy)]
pub struct CalleeBounds<'t> {
    generics: &'t [GenericParam],
}

impl<'t> CalleeBounds<'t> {
    pub fn new(generics: &'t [GenericParam]) -> Self {
        Self { generics }
    }

    pub fn variables_needing_owned_text(self, traits: TextTraits<'_>) -> Vec<GenericId> {
        (self.generics.iter())
            .map(|param| param.id)
            .filter(|generic| self.need_owned_text(*generic, traits))
            .collect()
    }

    pub fn need_owned_text(self, generic: GenericId, traits: TextTraits<'_>) -> bool {
        (self.of(generic).into_iter()).any(|bound| traits.owns_text_for(bound))
    }

    pub fn with_a_generic_argument(self) -> Vec<(GenericId, &'t Bound, GenericId)> {
        (self.generics.iter())
            .flat_map(|param| param.bounds.iter().map(|bound| (param.id, bound)))
            .filter_map(|(generic, bound)| match bound.argument {
                Some(Type::Generic(argument)) => Some((generic, bound, argument)),
                _ => None,
            })
            .collect()
    }

    pub fn of(self, generic: GenericId) -> Vec<&'t Bound> {
        (self.generics.iter())
            .filter(|param| param.id == generic)
            .flat_map(|param| &param.bounds)
            .collect()
    }
}
