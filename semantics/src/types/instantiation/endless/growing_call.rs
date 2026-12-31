use crate::source::Span;

pub(in crate::types::instantiation) struct GrowingCall {
    pub(in crate::types::instantiation) subject: String,
    pub(in crate::types::instantiation) types: [String; 2],
    pub(in crate::types::instantiation) site: Span,
    pub(in crate::types::instantiation) returning_site: Option<Span>,
    pub(in crate::types::instantiation) grows_by_references: bool,
}
