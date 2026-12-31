use std::fmt;
use std::path::{Path, PathBuf};

use super::measured_command::MeasuredCommand;

#[derive(Debug, PartialEq, Eq)]
pub struct MeasuredRun {
    command: MeasuredCommand,
    program: PathBuf,
}

impl MeasuredRun {
    const PROFILE_EXTENSION: &'static str = "callgrind";

    pub fn new(command: MeasuredCommand, program: PathBuf) -> Self {
        Self { command, program }
    }

    pub fn all_of(programs: &[PathBuf]) -> Vec<Self> {
        programs
            .iter()
            .flat_map(|program| {
                MeasuredCommand::ALL.map(|command| Self::new(command, program.clone()))
            })
            .collect()
    }

    pub fn command(&self) -> MeasuredCommand {
        self.command
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    pub fn directory(&self) -> &Path {
        self.program.parent().unwrap_or(Path::new("."))
    }

    pub fn result_name(&self) -> String {
        self.command.result_name(&self.program_name())
    }

    pub fn profile_within(&self, profiles: &Path) -> PathBuf {
        self.command
            .profiles_within(profiles)
            .join(self.program_name())
            .with_extension(Self::PROFILE_EXTENSION)
    }

    fn program_name(&self) -> String {
        self.program
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

impl fmt::Display for MeasuredRun {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "`{}` of `{}`",
            self.command.name(),
            self.program.display()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MeasuredRunFixture;

    impl MeasuredRunFixture {
        fn runs() -> Vec<MeasuredRun> {
            MeasuredRun::all_of(&["inventory", "invoices"].map(|program| {
                Path::new("/checkout/corpus")
                    .join(program)
                    .with_extension("knv")
            }))
        }

        fn described(describe: impl Fn(&MeasuredRun) -> String) -> Vec<String> {
            Self::runs().iter().map(describe).collect()
        }
    }

    #[test]
    fn runs_every_command_on_every_program_under_its_own_result_name() {
        assert_eq!(
            MeasuredRunFixture::described(MeasuredRun::result_name),
            ["inventory", "inventory:lint", "invoices", "invoices:lint"]
        );
    }

    #[test]
    fn writes_the_profiles_of_lint_runs_beside_those_of_emit_runs() {
        assert_eq!(
            MeasuredRunFixture::described(|run| {
                run.profile_within(Path::new("/profiles"))
                    .display()
                    .to_string()
            }),
            [
                "/profiles/inventory.callgrind",
                "/profiles/lint/inventory.callgrind",
                "/profiles/invoices.callgrind",
                "/profiles/lint/invoices.callgrind",
            ]
        );
    }

    #[test]
    fn names_the_command_and_the_program() {
        let run = MeasuredRun::new(
            MeasuredCommand::Lint,
            PathBuf::from("/checkout/corpus/inventory.knv"),
        );
        assert_eq!(
            run.to_string(),
            "`lint` of `/checkout/corpus/inventory.knv`"
        );
    }
}
