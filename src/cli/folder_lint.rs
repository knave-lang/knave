use super::counted_folder::CountedFolder;
use super::terminal::Terminal;
use super::walked_files::WalkedFiles;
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

    pub fn warnings(
        &self,
        terminal: &mut Terminal,
        walked: &WalkedFiles,
    ) -> Result<Diagnostics, RuleFailure> {
        let rules = self.rules_turned_on(terminal)?;
        if rules.is_empty() {
            return Ok(Diagnostics::default());
        }
        let folders: Vec<ModuleFolder> = walked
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
            source: terminal.sources().add_folder(folder.name),
            modules: folder.modules,
        }
    }
}
