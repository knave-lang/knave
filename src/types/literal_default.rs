use super::pasted_type::PastedType;
use super::signature_advice::SignatureAdvice;

#[derive(Clone)]
pub struct LiteralDefault {
    pub parameter: String,
    pub default: String,
    pub calls: Vec<PastedType>,
    pub values: Vec<PastedType>,
    pub advice: SignatureAdvice,
}
