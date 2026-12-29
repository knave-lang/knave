use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;
use crate::types::PastedType;

pub struct UntiedNames {
    pub method: String,
    pub implementor: PastedType,
    pub parameter: String,
}

pub(super) struct UntiedBorrowProblems;

impl UntiedBorrowProblems {
    pub fn implementor_argument_in_result(names: &UntiedNames, span: Span) -> Diagnostic {
        Self::argument_in_result(names, span).with_help(format!(
            "write `self` in place of `{}` for this parameter in the trait",
            names.implementor
        ))
    }

    pub fn borrowed_argument_in_result(names: &UntiedNames, span: Span) -> Diagnostic {
        Self::argument_in_result(names, span).with_help(format!(
            "build the `{}` in a function outside the trait",
            names.implementor
        ))
    }

    fn argument_in_result(names: &UntiedNames, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNTIED_IMPLEMENTOR_BORROW,
            format!(
                "`{}` returns a `{}`, which cannot hold the borrow in `{}`",
                names.method, names.implementor, names.parameter
            ),
            Label::new(span, "this borrow reaches the result"),
        )
        .with_note(format!(
            "a trait signature cannot name the lifetime that `{}` holds",
            names.implementor
        ))
    }

    pub fn implementor_borrow_in_static_result(names: &UntiedNames, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNTIED_IMPLEMENTOR_BORROW,
            format!(
                "`{}` returns a borrow that cannot come from `{}`",
                names.method, names.parameter
            ),
            Label::new(span, "the result borrows from this value"),
        )
        .with_note(
            "no parameter of the trait's signature holds a borrow, so the result takes the `'static` lifetime",
        )
        .with_help("take this parameter as `(ref self)` in the trait, so the result can borrow from it")
    }

    pub fn implementor_borrow_in_tied_result(
        names: &UntiedNames,
        signature: &PastedType,
        span: Span,
    ) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNTIED_IMPLEMENTOR_BORROW,
            format!(
                "`{}` returns a borrow that cannot come from `{}`",
                names.method, names.parameter
            ),
            Label::new(span, "the result borrows from this value"),
        )
        .with_note("the trait's signature lets the result borrow only from its reference parameters")
        .with_help(format!(
            "take this parameter as `(ref self)` in the trait's signature `{signature}`, so the result can borrow from it"
        ))
    }
}
