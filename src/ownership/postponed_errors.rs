use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub struct PostponedErrors {
    reports: Diagnostics,
}

impl PostponedErrors {
    pub fn is_empty(&self) -> bool {
        self.reports.is_empty()
    }

    pub fn confirmed_by(mut self, found: Diagnostics) -> Self {
        let later = Self { reports: found };
        self.reports.retain(|report| later.knows(report));
        self.extended_by(later.reports)
    }

    pub fn extended_by(mut self, found: Diagnostics) -> Self {
        let unknown = self.without_known(found);
        self.reports.extend(unknown);
        self
    }

    pub fn joined_to(self, found: Diagnostics) -> Diagnostics {
        let mut joined = self.without_known(found);
        joined.extend(self.reports);
        joined
    }

    fn without_known(&self, mut found: Diagnostics) -> Diagnostics {
        found.retain(|diagnostic| !self.knows(diagnostic));
        found
    }

    fn knows(&self, diagnostic: &Diagnostic) -> bool {
        (self.reports.in_source_order().into_iter()).any(|known| {
            known.code() == diagnostic.code()
                && known.primary().span() == diagnostic.primary().span()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::PostponedErrors;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label};
    use crate::source::{SourceId, SourceMap, Span};

    struct ErrorsFixture {
        source: SourceId,
    }

    impl ErrorsFixture {
        fn new() -> Self {
            Self {
                source: SourceMap::default().add("fixture.knv", "(size make)"),
            }
        }

        fn error(&self, code: DiagnosticCode, start: usize, title: &str) -> Diagnostics {
            let span = Span::new(self.source, start..start + 1);
            Diagnostic::error(code, title, Label::new(span, "here")).into()
        }

        fn titles(diagnostics: &Diagnostics) -> Vec<&str> {
            (diagnostics.in_source_order().into_iter())
                .map(Diagnostic::title)
                .collect()
        }
    }

    #[test]
    fn a_later_run_keeps_the_first_wording_of_each_report_it_confirms() {
        let fixture = ErrorsFixture::new();
        let postponed = PostponedErrors::default()
            .confirmed_by(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "first"))
            .confirmed_by(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "second"));
        let again = fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "third");
        assert_eq!(
            ErrorsFixture::titles(&postponed.joined_to(again)),
            ["first"]
        );
    }

    #[test]
    fn a_later_run_drops_each_report_it_does_not_confirm() {
        let fixture = ErrorsFixture::new();
        let postponed = PostponedErrors::default()
            .confirmed_by(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "refuted"))
            .confirmed_by(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 1, "found"));
        let nothing = Diagnostics::default();
        assert_eq!(
            ErrorsFixture::titles(&postponed.joined_to(nothing)),
            ["found"]
        );
    }

    #[test]
    fn an_extension_keeps_each_report_that_a_later_run_does_not_repeat() {
        let fixture = ErrorsFixture::new();
        let code = DiagnosticCode::KEPT_TEMPORARY_ARGUMENT;
        let mut again = fixture.error(code.clone(), 0, "repeated");
        again.extend(fixture.error(code.clone(), 1, "second"));
        let kept = PostponedErrors::default()
            .extended_by(fixture.error(code, 0, "first"))
            .extended_by(again)
            .extended_by(Diagnostics::default());
        assert_eq!(
            ErrorsFixture::titles(&kept.joined_to(Diagnostics::default())),
            ["first", "second"]
        );
    }

    #[test]
    fn a_report_of_another_code_or_at_another_span_stays_beside_the_first() {
        let fixture = ErrorsFixture::new();
        let mut found = fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "first");
        found.extend(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 1, "elsewhere"));
        let postponed = PostponedErrors::default().confirmed_by(found);
        let other = fixture.error(DiagnosticCode::LOCAL_BORROW, 0, "other code");
        let mut titles = postponed.joined_to(other);
        titles.retain(|diagnostic| diagnostic.severity().is_error());
        assert_eq!(titles.len(), 3);
    }
}
