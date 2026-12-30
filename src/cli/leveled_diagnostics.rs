use super::lint_levels::LintLevels;
use crate::diagnostic::{Diagnostic, Diagnostics, Severity};
use crate::project::LintLevel;

pub struct LeveledDiagnostics<'d> {
    input: &'d Diagnostics,
    levels: &'d LintLevels,
}

impl<'d> LeveledDiagnostics<'d> {
    pub fn new(input: &'d Diagnostics, levels: &'d LintLevels) -> Self {
        Self { input, levels }
    }

    pub fn shown(&self) -> Diagnostics {
        self.input
            .into_iter()
            .filter_map(|diagnostic| self.leveled(diagnostic))
            .collect()
    }

    fn leveled(&self, diagnostic: &Diagnostic) -> Option<Diagnostic> {
        match self.levels.level_of_lint(diagnostic) {
            Some(LintLevel::Allow) => None,
            Some(LintLevel::Deny) => Some(Self::raised(diagnostic)),
            Some(LintLevel::Warn) | None => Some(diagnostic.clone()),
        }
    }

    fn raised(diagnostic: &Diagnostic) -> Diagnostic {
        diagnostic.clone().into_severity(Severity::Error)
    }
}

#[cfg(test)]
mod tests {
    use super::LeveledDiagnostics;
    use crate::cli::lint_levels::LintLevels;
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics, Label, Severity};
    use crate::project::LintLevel;
    use crate::source::{SourceId, Span};

    struct LevelsFixture;

    impl LevelsFixture {
        fn levels(level: LintLevel) -> LintLevels {
            [(DiagnosticCode::UNUSED_BINDING, level)]
                .into_iter()
                .collect()
        }

        fn warning(code: DiagnosticCode, start: usize) -> Diagnostic {
            let span = Span::new(SourceId::new(0), start..start + 1);
            Diagnostic::warning(code, "a fake warning", Label::new(span, "here"))
        }

        fn warnings(code: DiagnosticCode) -> Diagnostics {
            Diagnostics::from(Self::warning(code, 0))
        }

        fn shown(levels: &LintLevels, warnings: &Diagnostics) -> Vec<Severity> {
            let leveled = LeveledDiagnostics::new(warnings, levels);
            leveled
                .shown()
                .in_source_order()
                .into_iter()
                .map(Diagnostic::severity)
                .collect()
        }

        fn unused_binding_under(levels: &LintLevels) -> Vec<Severity> {
            Self::shown(levels, &Self::warnings(DiagnosticCode::UNUSED_BINDING))
        }
    }

    #[test]
    fn a_lint_with_no_written_level_prints_at_its_default() {
        let shown = LevelsFixture::unused_binding_under(&LintLevels::default());
        assert_eq!(shown, [Severity::Error]);
    }

    #[test]
    fn a_lint_with_no_written_level_beside_another_level_prints_at_its_default() {
        let levels = [(DiagnosticCode::UNREACHABLE_ARM, LintLevel::Allow)]
            .into_iter()
            .collect();
        let shown = LevelsFixture::unused_binding_under(&levels);
        assert_eq!(shown, [Severity::Error]);
    }

    #[test]
    fn warn_prints_the_lint_as_a_warning() {
        let shown = LevelsFixture::unused_binding_under(&LevelsFixture::levels(LintLevel::Warn));
        assert_eq!(shown, [Severity::Warning]);
    }

    #[test]
    fn allow_hides_the_lint() {
        let shown = LevelsFixture::unused_binding_under(&LevelsFixture::levels(LintLevel::Allow));
        assert!(shown.is_empty());
    }

    #[test]
    fn deny_prints_the_lint_as_an_error() {
        let shown = LevelsFixture::unused_binding_under(&LevelsFixture::levels(LintLevel::Deny));
        assert_eq!(shown, [Severity::Error]);
    }

    #[test]
    fn a_warning_that_is_no_lint_keeps_its_severity() {
        let warnings = LevelsFixture::warnings(DiagnosticCode::SECOND_TRAIT_PATH);
        let levels = LevelsFixture::levels(LintLevel::Deny);
        assert_eq!(
            LevelsFixture::shown(&levels, &warnings),
            [Severity::Warning]
        );
        let unleveled = LintLevels::default();
        assert_eq!(
            LevelsFixture::shown(&unleveled, &warnings),
            [Severity::Warning]
        );
    }

    #[test]
    fn applying_levels_keeps_the_order_of_the_diagnostics() {
        let mut warnings = LevelsFixture::warnings(DiagnosticCode::UNUSED_BINDING);
        warnings.push(LevelsFixture::warning(DiagnosticCode::UNREACHABLE_ARM, 5));
        warnings.extend(LevelsFixture::warnings(DiagnosticCode::UNUSED_PARAMETER));
        let levels = LevelsFixture::levels(LintLevel::Warn);
        let shown = LeveledDiagnostics::new(&warnings, &levels).shown();
        let codes: Vec<&str> = shown
            .into_iter()
            .filter_map(Diagnostic::code)
            .map(DiagnosticCode::as_str)
            .collect();
        assert_eq!(codes, ["L0801", "L0803", "L0806"]);
    }
}
