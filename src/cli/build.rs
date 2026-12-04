use super::build_options::BuildOptions;
use super::entry_argument::EntryArgument;
use super::exit_status::ExitStatus;
use super::program_binary::ProgramBinary;
use super::project_build::ProjectBuild;
use super::terminal::Terminal;

pub struct BuildCommand {
    entry: EntryArgument,
    options: BuildOptions,
}

impl BuildCommand {
    pub fn new(entry: EntryArgument, options: BuildOptions) -> Self {
        Self { entry, options }
    }

    pub fn run(self, terminal: &mut Terminal) -> ExitStatus {
        match self.build(terminal) {
            Ok(()) => ExitStatus::Success,
            Err(status) => status,
        }
    }

    fn build(self, terminal: &mut Terminal) -> Result<(), ExitStatus> {
        let builds_the_project = self.entry.defaults_to_project_entry();
        let program = self.entry.locate(terminal)?;
        match program.project().filter(|_| builds_the_project) {
            Some(project) => ProjectBuild::new(&program, project, &self.options).build(terminal),
            None => ProgramBinary::new(&program, &self.options)
                .build(terminal)
                .map(drop),
        }
    }
}
