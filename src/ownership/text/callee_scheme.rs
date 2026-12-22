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

    pub fn needs_owned_text(&self, generic: GenericId, traits: TextTraits<'_>) -> bool {
        self.generics
            .iter()
            .filter(|param| param.id == generic)
            .flat_map(|param| &param.bounds)
            .any(|bound| traits.owns_text_for(bound))
    }

    pub fn ties_parameters_at_one_type(&self, generic: GenericId) -> bool {
        self.signature().is_some_and(|(parameters, _)| {
            let tied: Vec<&Type> = (parameters.iter())
                .filter(|parameter| parameter.mentions(generic))
                .collect();
            tied.len() > 1 && tied.iter().all(|other| *other == tied[0])
        })
    }
}
