use std::path::Path;
use std::process::ExitCode;

use clap::Args;

use crate::base_revision::BaseRevision;
use crate::design::DesignRules;
use crate::failure::TaskFailure;
use crate::language_rules::LanguageRulesCensus;
use crate::production_lines::ProductionLineCensus;
use crate::ratchet_gate::RatchetGate;
use crate::test_lines::TestLineCensus;

#[derive(Args)]
pub struct RatchetTask {
    #[command(flatten)]
    base: BaseRevision,
}

impl RatchetTask {
    pub fn check_file_sizes(&self, workspace_root: &Path) -> Result<ExitCode, TaskFailure> {
        self.gate(workspace_root)?.run(&[
            &ProductionLineCensus,
            &TestLineCensus,
            &LanguageRulesCensus,
        ])
    }

    pub fn check_design_rules(&self, workspace_root: &Path) -> Result<ExitCode, TaskFailure> {
        self.gate(workspace_root)?.run(&[&DesignRules])
    }

    fn gate(&self, workspace_root: &Path) -> Result<RatchetGate, TaskFailure> {
        let fork_point = self.base.fork_point(workspace_root)?;
        Ok(RatchetGate::new(workspace_root, fork_point))
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::RatchetTask;
    use crate::base_revision::BaseRevision;

    #[derive(Parser)]
    struct CommandLine {
        #[command(flatten)]
        ratchet: RatchetTask,
    }

    impl CommandLine {
        fn base(arguments: &[&str]) -> BaseRevision {
            let command_line = [&["ratchet"], arguments].concat();
            Self::try_parse_from(command_line)
                .expect("the command line parses")
                .ratchet
                .base
        }
    }

    #[test]
    fn the_base_defaults_to_origin_main() {
        assert_eq!(CommandLine::base(&[]), BaseRevision::named("origin/main"));
    }

    #[test]
    fn the_command_line_names_the_base() {
        assert_eq!(
            CommandLine::base(&["--base", "HEAD^1"]),
            BaseRevision::named("HEAD^1")
        );
    }
}
