use crate::types::ty::PastedType;

#[derive(Clone)]
pub struct ResultLiteralDefault {
    pub function: String,
    pub default: String,
    pub use_types: Vec<PastedType>,
}
