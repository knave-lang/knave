use super::entry_argument::EntryArgument;
use super::exit_status::ExitStatus;
use super::project_inspection::ProjectInspection;
use super::terminal::Terminal;

pub struct CheckCommand {
    entry: EntryArgument,
}

impl CheckCommand {
    pub fn new(entry: EntryArgument) -> Self {
        Self { entry }
    }

    pub fn run(self, terminal: &mut Terminal) -> ExitStatus {
        ExitStatus::of(ProjectInspection::new(self.entry).run(terminal))
    }
}
