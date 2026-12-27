use crate::core::Keyword;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::types) struct BorrowedFieldProblems {
    field: String,
    change: Span,
}

pub(in crate::types) struct BorrowedFieldChange {
    pub(in crate::types) function: String,
    pub(in crate::types) owner: String,
    pub(in crate::types) stored: String,
    pub(in crate::types) site: Span,
}

impl BorrowedFieldProblems {
    pub(in crate::types) fn new(field: &str, change: Span) -> Self {
        Self {
            field: format!("{}{field}", Keyword::MARKER),
            change,
        }
    }

    pub(in crate::types) fn changed(&self, passed: &BorrowedFieldChange) -> Diagnostic {
        let field = &self.field;
        let BorrowedFieldChange {
            function,
            owner,
            stored,
            site,
        } = passed;
        Diagnostic::error(
            DiagnosticCode::CHANGED_BORROWED_FIELD,
            format!(
                "`{function}` changes `{field}`, but `{owner}` stores its `{field}` as a borrow"
            ),
            Label::new(
                *site,
                format!("this `{owner}` stores its `{field}` as `{stored}`"),
            ),
        )
        .with_label(Label::new(
            self.change,
            format!("the function changes `{field}` here"),
        ))
        .with_help(format!("pass a struct that owns its `{field}`"))
    }
}
