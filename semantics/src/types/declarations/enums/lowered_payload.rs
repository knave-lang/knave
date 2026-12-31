use super::enums::VariantPayload;
use crate::diagnostic::Diagnostic;

pub(in crate::types) struct LoweredPayload {
    pub(in crate::types) payload: VariantPayload,
    pub(in crate::types) problems: Vec<Diagnostic>,
    pub(in crate::types) bare_text: Vec<usize>,
}
