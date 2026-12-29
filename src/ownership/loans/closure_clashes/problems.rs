use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::ownership::moved_value_problems::{MoveSpans, MovedValueProblems};
use crate::source::Span;
use crate::types::ClosureKind;

pub struct LentUse {
    pub place: String,
    pub used: Span,
    pub lent: Span,
}

pub struct ClosureClashProblems;

impl ClosureClashProblems {
    pub fn changed_beside_a_closure(clash: &LentUse) -> Diagnostic {
        let place = &clash.place;
        Self::lent_in_the_call(
            clash,
            format!("`{place}` changes while a closure in the call still borrows it"),
            format!("`{place}` changes here"),
        )
        .with_help(format!(
            "change `{place}` before or after the call, or in only one argument of the call"
        ))
    }

    pub fn borrowed_beside_a_closure(clash: &LentUse) -> Diagnostic {
        let place = &clash.place;
        Self::lent_in_the_call(
            clash,
            format!("`{place}` is borrowed while a closure in the call still borrows it as `mut`"),
            format!("`{place}` is borrowed here"),
        )
        .with_help(format!(
            "bind what you need from `{place}` to a local before the call, and pass the local"
        ))
    }

    fn lent_in_the_call(clash: &LentUse, title: String, label: String) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::CONFLICTS_WITH_LOAN,
            title,
            Label::new(clash.used, label),
        )
        .with_label(Label::new(
            clash.lent,
            format!("a closure in the call borrows `{}` here", clash.place),
        ))
    }

    pub fn moved_into_a_closure(clash: &LentUse, holder: &str, later_use: Span) -> Diagnostic {
        let place = &clash.place;
        Diagnostic::error(
            DiagnosticCode::MOVED_WHILE_LENT,
            format!("`{place}` moves while `{holder}` still borrows it"),
            Label::new(clash.used, format!("`{place}` moves into this closure")),
        )
        .with_label(Label::new(
            clash.lent,
            format!("`{holder}` borrows `{place}` here"),
        ))
        .with_label(Label::new(
            later_use,
            format!("`{holder}` is used here, after the move"),
        ))
        .with_help(format!(
            "finish using `{holder}` before you make this closure, or bind a `clone` of `{place}` to a local and return the local from this closure"
        ))
    }

    pub fn changed_by_the_next_turn(clash: &LentUse, holder: &str) -> Diagnostic {
        let place = &clash.place;
        Diagnostic::error(
            DiagnosticCode::CONFLICTS_WITH_LOAN,
            format!("`{place}` changes while `{holder}` still borrows it"),
            Label::new(clash.used, format!("this tail call changes `{place}`")),
        )
        .with_label(Label::new(
            clash.lent,
            format!("`{holder}` borrows `{place}` here"),
        ))
        .with_note(format!(
            "`{holder}` holds a closure that a function returned, so it borrows `{place}` until its block ends"
        ))
        .with_help(format!(
            "bind `{holder}` in a block that ends before this call"
        ))
    }

    pub fn dropped_beneath_a_closure(clash: &LentUse, dropped: Span) -> Diagnostic {
        let place = &clash.place;
        Diagnostic::error(
            DiagnosticCode::LOCAL_BORROW,
            format!("`{place}` is dropped while a closure still borrows it"),
            Label::new(clash.lent, format!("the closure borrows `{place}` here")),
        )
        .with_label(Label::new(
            dropped,
            format!("`{place}` is dropped at the end of its block"),
        ))
        .with_help(format!(
            "bind `{place}` before the block, or use the closure inside the block"
        ))
    }

    pub fn passed_where_it_runs_again(function: &str, moved: Span, passed: Span) -> Diagnostic {
        let title = format!(
            "this closure is `{}`, but the parameter accepts `{}`",
            ClosureKind::FnOnce.keyword(),
            ClosureKind::Fn.keyword()
        );
        Diagnostic::error(
            DiagnosticCode::CLOSURE_KIND_MISMATCH,
            title,
            Label::new(moved, format!("`{function}` moves here")),
        )
        .with_label(Label::new(passed, "this closure is passed here"))
        .with_help(Self::calling_help(function))
    }

    pub fn called_again(closure: &str, function: &str, spans: MoveSpans) -> Diagnostic {
        MovedValueProblems::use_after_move(closure, spans)
            .with_note(format!(
                "`{closure}` runs once, because it moves the captured function `{function}`"
            ))
            .with_help(Self::calling_help(function))
    }

    fn calling_help(function: &str) -> String {
        format!("pass a closure that calls `{function}` in place of `{function}`")
    }
}
