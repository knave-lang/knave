use crate::source::Span;

pub(in crate::types) struct OpenItemSite<'a> {
    pub(in crate::types) trait_name: &'a str,
    pub(in crate::types) subject: &'a str,
    pub(in crate::types) subject_span: Span,
    pub(in crate::types) parameter: &'a str,
    pub(in crate::types) parameter_span: Span,
}
