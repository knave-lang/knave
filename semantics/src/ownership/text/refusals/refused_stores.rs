use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use crate::ownership::loans::LabeledSpans;
use crate::source::Span;
use crate::types::TypedProgram;

#[derive(Default)]
pub struct RefusedStores {
    diagnostics: Diagnostics,
}

impl RefusedStores {
    pub fn of(rewritten: Result<(), Diagnostics>) -> Self {
        Self {
            diagnostics: rewritten.err().unwrap_or_default(),
        }
    }

    pub fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }

    pub fn reported_with(
        &self,
        reported: Diagnostics,
        mut needs: Diagnostics,
        program: &TypedProgram,
    ) -> Diagnostics {
        needs.retain(|need| !self.explains_better(need) && !self.refuses_inside(need));
        let mismatched = LabeledSpans::of_code(&reported, &DiagnosticCode::FUNCTION_VALUE_MISMATCH);
        let mut kept = reported;
        kept.retain(|report| {
            !Self::refused_span(report).is_some_and(|refused| mismatched.labels(refused))
                && !(&needs).into_iter().any(|need| Self::repeats(need, report))
                && !Self::is_explained_by_a_macro(report, &needs, program)
                && !self.explains_mode_of(report)
        });
        kept.extend(needs);
        kept
    }

    fn explains_better(&self, need: &Diagnostic) -> bool {
        (&self.diagnostics)
            .into_iter()
            .filter(|refusal| Self::repeats(need, refusal))
            .any(|refusal| refusal.labels().count() >= need.labels().count())
    }

    fn refuses_inside(&self, need: &Diagnostic) -> bool {
        Self::refused_span(need).is_some_and(|whole| self.refuses_part_of(whole))
    }

    fn explains_mode_of(&self, report: &Diagnostic) -> bool {
        report.code() == Some(&DiagnosticCode::WRITTEN_MODE_MISMATCH)
            && (report.labels().next()).is_some_and(|borrow| self.refuses_part_of(borrow.span()))
    }

    fn refuses_part_of(&self, whole: Span) -> bool {
        (&self.diagnostics)
            .into_iter()
            .filter_map(Self::refused_span)
            .any(|part| part != whole && whole.contains(part))
    }

    fn repeats(need: &Diagnostic, refusal: &Diagnostic) -> bool {
        Self::refused_span(need).is_some_and(|span| Self::refused_span(refusal) == Some(span))
    }

    fn is_explained_by_a_macro(
        report: &Diagnostic,
        needs: &Diagnostics,
        program: &TypedProgram,
    ) -> bool {
        Self::refused_span(report)
            .filter(|refused| program.macros.field_reader(*refused).is_some())
            .is_some_and(|refused| {
                (needs.into_iter())
                    .filter_map(Self::refused_span)
                    .any(|field| refused.contains(field))
            })
    }

    fn refused_span(report: &Diagnostic) -> Option<Span> {
        let label = report.labels().next()?;
        (report.code() == Some(&DiagnosticCode::NEEDS_OWNERSHIP)).then(|| label.span())
    }
}
