use super::BindingId;
use crate::source::Span;

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct NamedFunction {
    pub binding: BindingId,
    pub signature: Option<Span>,
}
