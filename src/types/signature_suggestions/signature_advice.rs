use crate::types::pasted_type::PastedType;

#[derive(Clone)]
pub enum SignatureAdvice {
    OneType(PastedType),
    TypeParameter(PastedType),
}
