use super::pasted_type::PastedType;
use crate::source::Span;

#[derive(Clone)]
pub struct ResultLiteralDefault {
    pub function: String,
    pub default: String,
    pub use_types: Vec<PastedType>,
    pub signature: PastedType,
    pub mismatch_spans: Vec<Span>,
}
