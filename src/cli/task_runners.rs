use std::path::PathBuf;

use super::exit_status::ExitStatus;
use super::form_block::FormBlock;
use super::project_program::ProgramRefusal;
use super::task_catalog::{EnteredProgram, TaskCatalog};
use super::task_name::TaskName;
use super::task_target::TaskTarget;
use super::terminal::Terminal;
use crate::build::BuildProfile;
use crate::diagnostic::Diagnostics;
use crate::reader::StringLiteral;

pub struct TaskRunners<'c> {
    catalog: &'c TaskCatalog,
}

impl<'c> TaskRunners<'c> {
    pub fn new(catalog: &'c TaskCatalog) -> Self {
        Self { catalog }
    }

    pub fn build(
        &self,
        terminal: &mut Terminal,
        task: &dyn TaskTarget,
        profile: BuildProfile,
    ) -> Result<PathBuf, ExitStatus> {
        let signatures = self
            .catalog
            .signatures(terminal, std::slice::from_ref(task.name()))
            .map_err(|refusal| Self::report_refusal(terminal, refusal))?;
        let runner = Self::runner(task.name(), &signatures[0]);
        let entered = self.catalog.entered_program(terminal, &runner)?;
        let checked = terminal.checking().check(&entered.program)?;
        let emitted = terminal.emission()?.emit(&checked)?;
        terminal
            .crate_build()
            .compile(&emitted, task.route().as_ref(), profile)?;
        Ok(task.binary().to_path_buf())
    }

    pub fn check(&self, terminal: &mut Terminal) -> Result<Diagnostics, ExitStatus> {
        let checked = self
            .program(terminal)
            .map_err(|refusal| Self::report_refusal(terminal, refusal))
            .and_then(|entered| terminal.checking().check_keeping_warnings(&entered.program));
        self.catalog
            .exports()
            .and(checked)
            .map(|checked| checked.warnings)
    }

    pub fn program(&self, terminal: &mut Terminal) -> Result<EnteredProgram, ProgramRefusal> {
        let names = self.catalog.names(terminal)?;
        let signatures = self.catalog.signatures(terminal, &names)?;
        let runners: Vec<String> = names
            .iter()
            .zip(&signatures)
            .map(|(name, signature)| Self::runner(name, signature))
            .collect();
        let block = FormBlock::of(&runners);
        Ok(self.catalog.entered_program(terminal, &block.text)?)
    }

    fn report_refusal(terminal: &Terminal, refusal: ProgramRefusal) -> ExitStatus {
        refusal.reported_by(|refusal| terminal.source_report().report(&refusal))
    }

    fn runner(name: &TaskName, signature: &str) -> String {
        format!(
            "(run-task {} {})",
            StringLiteral::quoted(name.as_str()),
            StringLiteral::quoted(signature)
        )
    }
}
