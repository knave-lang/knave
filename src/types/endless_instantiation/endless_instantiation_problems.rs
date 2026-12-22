use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(super) struct GrowingCall {
    pub(super) subject: String,
    pub(super) types: [String; 2],
    pub(super) site: Span,
    pub(super) returning_site: Option<Span>,
    pub(super) grows_by_references: bool,
}

pub(super) struct EndlessInstantiationProblems;

impl EndlessInstantiationProblems {
    pub(super) fn growing_call(call: &GrowingCall) -> Diagnostic {
        let GrowingCall { subject, types, .. } = call;
        let [first, second] = types;
        let diagnostic = Diagnostic::error(
            DiagnosticCode::ENDLESS_INSTANTIATION,
            format!("this call needs `{subject}` for infinitely many types"),
            Label::new(call.site, "the type grows each time this code runs"),
        )
        .with_note(format!(
            "`{subject}` is compiled once for each type it is used with: `{first}`, then `{second}`, and so on without end"
        ))
        .with_help(Self::help(call));
        match call.returning_site {
            Some(site) => diagnostic.with_label(Label::new(site, "this leads back to that call")),
            None => diagnostic,
        }
    }

    fn help(call: &GrowingCall) -> &'static str {
        if call.grows_by_references {
            "keep the type the same each time, such as with a `clone` of the value in place of a borrow of it"
        } else {
            "keep the type the same each time, such as by passing the value without wrapping it again"
        }
    }
}
