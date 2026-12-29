use crate::reader::{Form, Symbol};
use crate::source::Span;

pub(super) struct NotedTerm {
    pub term: Symbol,
    pub span: Span,
}

impl NotedTerm {
    pub fn written_as(form: &Form) -> Option<Self> {
        Some(Self {
            term: form.as_symbol()?.clone(),
            span: form.span(),
        })
    }
}
