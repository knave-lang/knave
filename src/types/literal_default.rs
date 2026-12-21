use super::pasted_type::PastedType;

#[derive(Clone)]
pub struct LiteralDefault {
    pub parameter: String,
    pub default: String,
    pub calls: Vec<PastedType>,
    pub values: Vec<PastedType>,
    pub signature: PastedType,
    pub generic_signature: PastedType,
}
