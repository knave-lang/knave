use crate::source::Span;

pub(super) struct GrowingCall {
    pub(super) subject: String,
    pub(super) types: [String; 2],
    pub(super) site: Span,
    pub(super) returning_site: Option<Span>,
    pub(super) grows_by_references: bool,
}
