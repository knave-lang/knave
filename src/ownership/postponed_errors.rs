use crate::diagnostic::{Diagnostic, Diagnostics};

#[derive(Default)]
pub struct PostponedErrors {
    first_reports: Diagnostics,
}

impl PostponedErrors {
    pub fn is_empty(&self) -> bool {
        self.first_reports.is_empty()
    }

    pub fn learn(&mut self, found: Diagnostics) {
        let unknown = self.without_known(found);
        self.first_reports.extend(unknown);
    }

    pub fn joined_to(self, found: Diagnostics) -> Diagnostics {
        let mut joined = self.without_known(found);
        joined.extend(self.first_reports);
        joined
    }

    fn without_known(&self, mut found: Diagnostics) -> Diagnostics {
        found.retain(|diagnostic| !self.knows(diagnostic));
        found
    }

    fn knows(&self, diagnostic: &Diagnostic) -> bool {
        (self.first_reports.in_source_order().into_iter()).any(|known| {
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
    fn the_first_report_at_a_span_replaces_each_later_report_of_the_same_code() {
        let fixture = ErrorsFixture::new();
        let mut postponed = PostponedErrors::default();
        postponed.learn(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "first"));
        postponed.learn(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "second"));
        let again = fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "third");
        assert_eq!(
            ErrorsFixture::titles(&postponed.joined_to(again)),
            ["first"]
        );
    }

    #[test]
    fn a_report_of_another_code_or_at_another_span_stays_beside_the_first() {
        let fixture = ErrorsFixture::new();
        let mut postponed = PostponedErrors::default();
        postponed.learn(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 0, "first"));
        postponed.learn(fixture.error(DiagnosticCode::LENT_LOCAL_BORROW, 1, "elsewhere"));
        let other = fixture.error(DiagnosticCode::LOCAL_BORROW, 0, "other code");
        let mut titles = postponed.joined_to(other);
        titles.retain(|diagnostic| diagnostic.severity().is_error());
        assert_eq!(titles.len(), 3);
    }
}
