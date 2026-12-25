use crate::source::{SourceMap, Span};

pub(super) struct UndefinedRead {
    pub(super) name: String,
    pub(super) span: Span,
}

impl UndefinedRead {
    pub(super) fn message(&self, sources: &SourceMap) -> String {
        format!(
            "{}: a lint rule reads `{}`, which has no definition",
            sources.locations().named(self.span),
            self.name
        )
    }
}
