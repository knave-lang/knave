use std::path::Path;

use super::counted_folder::CountedFolder;
use super::exit_status::ExitStatus;
use super::folder_census::FolderCensus;
use super::terminal::Terminal;
use crate::diagnostic::{CodeStage, DiagnosticCode, Diagnostics};
use crate::lint::{ModuleFolder, ProjectLinter, ProjectRule, RuleFailure, RuleProgram};
use crate::project::LintLevel;
use crate::reader::Form;

pub struct FolderLint<'r> {
    rules: &'r RuleProgram,
}

impl<'r> FolderLint<'r> {
    pub fn new(rules: &'r RuleProgram) -> Self {
        Self { rules }
    }

    pub fn warnings<'f>(
        &self,
        terminal: &mut Terminal,
        files: impl FnOnce() -> Result<Vec<&'f Path>, ExitStatus>,
    ) -> Result<Diagnostics, RuleFailure> {
        let rules = self.rules_turned_on(terminal)?;
        if rules.is_empty() {
            return Ok(Diagnostics::default());
        }
        let Ok(files) = files() else {
            return Ok(Diagnostics::default());
        };
        let folders: Vec<ModuleFolder> = FolderCensus::of(&files)
            .folders()
            .into_iter()
            .map(|folder| Self::located(terminal, folder))
            .collect();
        self.linter(terminal).lint(rules, &folders)
    }

    fn rules_turned_on(&self, terminal: &Terminal) -> Result<Vec<ProjectRule>, RuleFailure> {
        let lints = terminal.source_report().lints();
        let names = self.linter(terminal).rule_names()?;
        Ok(names
            .into_iter()
            .map(|name| (Self::code_of(&name), name))
            .filter(|(code, _)| lints.level_of(code) != Some(LintLevel::Allow))
            .map(|(code, name)| ProjectRule {
                name,
                threshold: lints.threshold_of(&code),
            })
            .collect())
    }

    fn linter<'t>(&'t self, terminal: &'t Terminal) -> ProjectLinter<'t> {
        ProjectLinter::new(self.rules, terminal.source_report().sources())
    }

    fn code_of(rule: &Form) -> DiagnosticCode {
        rule.as_symbol()
            .and_then(|symbol| CodeStage::LINTS.code_named(symbol.name()))
            .expect("each project rule names a lint")
    }

    fn located(terminal: &mut Terminal, folder: CountedFolder) -> ModuleFolder {
        ModuleFolder {
            source: terminal.sources().paths().add_folder(folder.name),
            modules: folder.modules,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::rc::Rc;

    use super::FolderLint;
    use crate::cli::exit_status::ExitStatus;
    use crate::cli::lint_levels::LintLevels;
    use crate::cli::recorded_output::RecordedOutput;
    use crate::cli::terminal::Terminal;
    use crate::cli::terminal_settings::TerminalSettings;
    use crate::diagnostic::DiagnosticCode;
    use crate::lint::RuleProgram;
    use crate::project::LintLevel;

    struct FolderLintFixture {
        rules: RuleProgram,
        terminal: Terminal,
    }

    impl FolderLintFixture {
        const CROWD: usize = 16;

        fn at(level: LintLevel) -> Self {
            let levels: LintLevels = [(DiagnosticCode::FOLDER_MODULES, level)]
                .into_iter()
                .collect();
            let output = Rc::new(RecordedOutput::default());
            Self {
                rules: RuleProgram::of_built_prelude(),
                terminal: Terminal::new(
                    TerminalSettings::reporting_to(output).leveling_lints_by(levels),
                ),
            }
        }

        fn warnings<'f>(
            &mut self,
            files: impl FnOnce() -> Result<Vec<&'f Path>, ExitStatus>,
        ) -> usize {
            FolderLint::new(&self.rules)
                .warnings(&mut self.terminal, files)
                .expect("the lint rules run")
                .len()
        }
    }

    #[test]
    fn a_rule_that_is_off_asks_for_no_files() {
        let warnings = FolderLintFixture::at(LintLevel::Allow)
            .warnings(|| panic!("a rule that is off needs no files"));
        assert_eq!(warnings, 0);
    }

    #[test]
    fn a_rule_that_is_on_warns_of_a_crowded_folder() {
        let crowd = vec![Path::new("src/part.knv"); FolderLintFixture::CROWD];
        let warnings = FolderLintFixture::at(LintLevel::Warn).warnings(|| Ok(crowd));
        assert_eq!(warnings, 1);
    }

    #[test]
    fn a_failed_walk_gives_no_warning() {
        let warnings =
            FolderLintFixture::at(LintLevel::Warn).warnings(|| Err(ExitStatus::UsageError));
        assert_eq!(warnings, 0);
    }
}
