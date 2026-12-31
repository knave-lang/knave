use crate::diagnostic::{DiagnosticCode, Diagnostics};
use crate::ownership::loans::LabeledSpans;
use crate::source::Span;
use crate::types::TypedArgument;

#[derive(Default)]
pub struct RefusedCalls {
    calls: Vec<RefusedCall>,
}

struct RefusedCall {
    unchangeable: Span,
    passed: Vec<Span>,
}

impl RefusedCalls {
    const REFUSALS_OF_A_PASSED_BORROW: [DiagnosticCode; 2] = [
        DiagnosticCode::WRITTEN_MODE_MISMATCH,
        DiagnosticCode::NEEDS_OWNERSHIP,
    ];

    pub(super) fn add(&mut self, unchangeable: &TypedArgument, arguments: &[TypedArgument]) {
        self.calls.push(RefusedCall {
            unchangeable: unchangeable.value.span,
            passed: (arguments.iter())
                .map(|argument| argument.value.span)
                .collect(),
        });
    }

    pub fn extend(&mut self, later: Self) {
        self.calls.extend(later.calls);
    }

    pub fn with_one_error_each(&self, mut found: Diagnostics) -> Diagnostics {
        let doubled = self.refused_for_a_passed_borrow_in(&found);
        found.retain(|report| {
            report.code() != Some(&DiagnosticCode::INFERRED_MUT_OF_COPY)
                || !doubled.contains(&report.primary().span())
        });
        found
    }

    fn refused_for_a_passed_borrow_in(&self, found: &Diagnostics) -> Vec<Span> {
        let refused =
            Self::REFUSALS_OF_A_PASSED_BORROW.map(|code| LabeledSpans::of_code(found, &code));
        (self.calls.iter())
            .filter(|call| (refused.iter()).any(|spans| spans.cover_any(&call.passed)))
            .map(|call| call.unchangeable)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{RefusedCall, RefusedCalls};
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceId, Span};

    struct ErrorsFixture;

    impl ErrorsFixture {
        fn span(start: usize) -> Span {
            Span::new(SourceId::new(0), start..start + 1)
        }

        fn error(code: DiagnosticCode, start: usize) -> Diagnostics {
            Diagnostic::error(code, "refused", Label::new(Self::span(start), "here")).into()
        }

        fn unchangeable_at(start: usize) -> Diagnostics {
            Self::error(DiagnosticCode::INFERRED_MUT_OF_COPY, start)
        }

        fn call_of(unchangeable: usize, beside: usize) -> RefusedCalls {
            RefusedCalls {
                calls: vec![RefusedCall {
                    unchangeable: Self::span(unchangeable),
                    passed: vec![Self::span(beside)],
                }],
            }
        }
    }

    #[test]
    fn a_call_refused_for_a_passed_borrow_keeps_only_that_error() {
        for code in RefusedCalls::REFUSALS_OF_A_PASSED_BORROW {
            let mut found = ErrorsFixture::unchangeable_at(0);
            found.extend(ErrorsFixture::error(code.clone(), 1));
            let kept = ErrorsFixture::call_of(0, 1).with_one_error_each(found);
            assert_eq!(kept.len(), 1);
            assert_eq!(kept.in_source_order()[0].code(), Some(&code));
        }
    }

    #[test]
    fn a_call_keeps_its_error_beside_a_refusal_of_another_call() {
        let mut found = ErrorsFixture::unchangeable_at(0);
        found.extend(ErrorsFixture::error(DiagnosticCode::NEEDS_OWNERSHIP, 5));
        let kept = ErrorsFixture::call_of(0, 1).with_one_error_each(found);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn a_changed_argument_keeps_an_error_of_another_kind() {
        let mut found = ErrorsFixture::error(DiagnosticCode::USE_AFTER_MOVE, 0);
        found.extend(ErrorsFixture::error(DiagnosticCode::NEEDS_OWNERSHIP, 1));
        let kept = ErrorsFixture::call_of(0, 1).with_one_error_each(found);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn a_call_keeps_its_error_beside_an_error_of_another_kind() {
        let mut found = ErrorsFixture::unchangeable_at(0);
        found.extend(ErrorsFixture::unchangeable_at(1));
        let kept = ErrorsFixture::call_of(0, 1).with_one_error_each(found);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn the_calls_of_a_later_run_join_those_of_the_first() {
        let mut calls = ErrorsFixture::call_of(8, 9);
        calls.extend(ErrorsFixture::call_of(0, 1));
        let mut found = ErrorsFixture::unchangeable_at(0);
        found.extend(ErrorsFixture::error(DiagnosticCode::NEEDS_OWNERSHIP, 1));
        assert_eq!(calls.with_one_error_each(found).len(), 1);
    }
}
