use super::pasted_type::PastedType;

#[derive(Clone)]
pub enum SignatureAdvice {
    OneType(PastedType),
    TypeParameter(PastedType),
}
