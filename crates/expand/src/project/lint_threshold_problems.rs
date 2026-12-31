use super::lint_threshold::LintThreshold;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label, Suggestion};
use crate::source::Span;

pub(super) struct LintThresholdProblems;

impl LintThresholdProblems {
    pub(super) fn malformed(span: Span, lint: &str) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::MALFORMED_LINT_THRESHOLD,
            format!("the threshold of `{lint}` is not a whole number in range"),
            Label::new(span, "not a threshold"),
        )
        .with_help(format!(
            "write a whole number from 0 to {}",
            LintThreshold::MAXIMUM
        ))
    }

    pub(super) fn two_thresholds(span: Span, first: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::DUPLICATE_PROJECT_ENTRY,
            "a lint entry gives two thresholds",
            Label::new(span, "a second threshold"),
        )
        .with_label(Label::new(first, "the first threshold"))
        .with_help("keep one threshold for each lint")
    }

    pub(super) fn taken_by_no_rule(span: Span, lint: &str, level: &str) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNREAD_LINT_THRESHOLD,
            format!("`{lint}` takes no threshold"),
            Label::new(span, "nothing reads this number"),
        )
        .with_help(format!(
            "give the lint a level alone, as in `({lint} {level})`"
        ))
    }

    pub(super) fn unread(span: Span, lint: &str, fix: Suggestion) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::UNREAD_LINT_THRESHOLD,
            format!("`{lint}` is off, so nothing reads its threshold"),
            Label::new(span, "nothing reads this number"),
        )
        .with_suggestion("turn the lint on", fix)
    }
}
