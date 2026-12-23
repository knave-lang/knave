use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;
use crate::types::changed_operand::{ChangedOperand, OperandChange};
use crate::types::needed_trait::NeededTrait;

pub(in crate::types) struct ClauseProblems;

impl ClauseProblems {
    pub(in crate::types) fn clause_drops_a_borrow(
        argument: usize,
        passed: &str,
        clause: Span,
    ) -> Diagnostic {
        Self::dropped_borrow(
            clause,
            format!(
                "this clause passes `{{{argument}}}` without the template's borrow, and here `{{{argument}}}` is `{passed}`, not a shared reference"
            ),
        )
    }

    pub(in crate::types) fn clause_type_unsettled(argument: usize, clause: Span) -> Diagnostic {
        Self::dropped_borrow(
            clause,
            format!(
                "this clause passes `{{{argument}}}` without the template's borrow, and its type for `{{{argument}}}` cannot be settled from the clause's target"
            ),
        )
    }

    pub(in crate::types) fn trait_clause_drops_a_borrow(
        argument: usize,
        clause: Span,
    ) -> Diagnostic {
        Self::dropped_borrow(
            clause,
            format!(
                "this clause names a trait, so it cannot pass `{{{argument}}}` without the template's borrow"
            ),
        )
    }

    fn dropped_borrow(clause: Span, reason: String) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::CLAUSE_PASSES_ARGUMENTS_UNLIKE_TEMPLATE,
            "a `rust` clause must pass its arguments as its template does",
            Label::new(clause, reason),
        )
        .with_help("borrow the placeholder as the template does")
    }

    pub(in crate::types) fn uncopied_operand(
        changed: ChangedOperand,
        passed: &str,
        copy: &str,
    ) -> Diagnostic {
        let argument = changed.argument;
        let difference = match changed.change {
            OperandChange::Made => format!(
                "this clause makes `{{{argument}}}` an operator's operand where the template does not"
            ),
            OperandChange::Dropped => format!(
                "this clause does not make `{{{argument}}}` an operator's operand where the template does"
            ),
        };
        Diagnostic::error(
            DiagnosticCode::CLAUSE_PASSES_ARGUMENTS_UNLIKE_TEMPLATE,
            "a `rust` clause must pass its arguments as its template does",
            Label::new(
                changed.clause,
                format!(
                    "{difference}, and here `{{{argument}}}` is `{passed}`, which does not implement `{copy}`"
                ),
            ),
        )
        .with_help("pass the placeholder as the template does")
    }

    pub(in crate::types) fn covered_clause(clause: Span, earlier: Span) -> Diagnostic {
        Self::unreachable_clause(clause, earlier, "an earlier clause covers this target")
            .with_help("move the narrower clause first")
    }

    pub(in crate::types) fn repeated_clause(clause: Span, earlier: Span) -> Diagnostic {
        Self::unreachable_clause(clause, earlier, "an earlier clause has this target")
            .with_help("remove the repeated clause")
    }

    pub(in crate::types) fn unmet_bound(
        clause: Span,
        chooser: &str,
        needed: &NeededTrait<'_>,
    ) -> Diagnostic {
        let bound = needed.bound();
        Diagnostic::error(
            DiagnosticCode::CLAUSE_MISSES_BOUND,
            "this clause can never be chosen",
            Label::new(clause, format!("this type does not implement `{bound}`")),
        )
        .with_note(format!(
            "a call chooses a clause by the type of `{chooser}`, which must implement `{bound}`"
        ))
        .with_help("remove the clause")
    }

    fn unreachable_clause(clause: Span, earlier: Span, reason: &str) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::COVERED_CLAUSE,
            "this clause can never be chosen",
            Label::new(clause, reason),
        )
        .with_label(Label::new(earlier, "this clause comes first"))
    }
}
