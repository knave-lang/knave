use crate::types::ty::PastedType;

#[derive(Clone)]
pub struct LiteralDefault {
    pub parameter: String,
    pub default: String,
    pub calls: Vec<PastedType>,
    pub values: Vec<PastedType>,
}
