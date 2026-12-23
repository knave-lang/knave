use rustc_hash::FxHashSet;

use crate::diagnostic::{DiagnosticCode, Diagnostics};
use crate::source::Span;

#[derive(Clone, PartialEq, Eq, Hash)]
pub(in crate::types) struct ErrorPlace {
    code: Option<DiagnosticCode>,
    span: Span,
}

impl ErrorPlace {
    pub(super) fn all_in(diagnostics: &Diagnostics) -> FxHashSet<Self> {
        (diagnostics.into_iter())
            .filter(|diagnostic| diagnostic.severity().is_error())
            .map(|error| Self {
                code: error.code().cloned(),
                span: error.primary().span(),
            })
            .collect()
    }
}
