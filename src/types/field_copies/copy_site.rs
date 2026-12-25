use super::copy_key::CopyKey;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::types) struct CopySite {
    pub(super) caller: Option<CopyKey>,
    pub(super) type_text: Option<Span>,
    pub(super) reader: BindingId,
    pub(super) span: Span,
}
