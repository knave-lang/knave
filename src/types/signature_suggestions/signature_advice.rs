use super::suggested_scheme::SuggestedScheme;
use crate::types::pasted_type::PastedType;

#[derive(Clone)]
pub enum SignatureAdvice {
    OneType(PastedType),
    TypeParameter {
        shown: SuggestedScheme,
        narrower: Option<Box<SuggestedScheme>>,
    },
}

impl SignatureAdvice {
    pub fn count_refused(&self, refuses: impl Fn(&SuggestedScheme) -> bool) -> usize {
        match self {
            Self::OneType(_) => 0,
            Self::TypeParameter { shown, narrower } => {
                let signatures = std::iter::once(shown).chain(narrower.as_deref());
                signatures
                    .take_while(|signature| refuses(signature))
                    .count()
            }
        }
    }
}
