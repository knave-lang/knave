use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::types) struct LentViewProblems;

impl LentViewProblems {
    pub(in crate::types) fn no_shared_borrow(view: Span) -> Diagnostic {
        Self::unmet_view(view, "this is not a shared borrow".to_string())
    }

    pub(in crate::types) fn names_no_type(view: Span) -> Diagnostic {
        Self::unmet_view(
            view,
            "this borrows no type that has a name, so no parameter's type decides for it"
                .to_string(),
        )
    }

    pub(in crate::types) fn does_not_meet(view: Span, borrow: &str) -> Diagnostic {
        Self::unmet_view(
            view,
            format!("a borrow of this form's result is `{borrow}`, which does not meet this type"),
        )
    }

    fn unmet_view(view: Span, reason: String) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNMET_LENT_VIEW,
            "this `lent` rendering can never be used",
            Label::new(view, reason),
        )
        .with_help("write a shared borrow of the form's result, or of the slice or `str` that a borrow of it meets")
    }
}
