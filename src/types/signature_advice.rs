use super::pasted_type::PastedType;
use super::suggested_scheme::SuggestedScheme;

#[derive(Clone)]
pub enum SignatureAdvice {
    OneType(PastedType),
    TypeParameter(SuggestedScheme),
}
