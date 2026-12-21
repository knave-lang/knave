use crate::source::Span;

pub(super) struct OpenItemSite<'a> {
    pub(super) trait_name: &'a str,
    pub(super) subject: &'a str,
    pub(super) subject_span: Span,
    pub(super) parameter: &'a str,
    pub(super) parameter_span: Span,
}
