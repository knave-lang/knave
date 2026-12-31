use crate::core::BindingId;
use crate::source::Span;
use crate::types::field_copies::CopyKey;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::types) struct CopySite {
    pub(in crate::types::field_copies) caller: Option<CopyKey>,
    pub(in crate::types::field_copies) type_text: Option<Span>,
    pub(in crate::types::field_copies) reader: BindingId,
    pub(in crate::types::field_copies) span: Span,
}
