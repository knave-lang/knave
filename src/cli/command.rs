use clap::Subcommand;

use super::entry_argument::EntryArgument;
use super::exit_status::ExitStatus;
use super::inspection_command::InspectionCommand;
use super::interpret::InterpretCommand;
use super::program_command::ProgramCommand;
use super::project_command::ProjectCommand;
use super::release_flag::ReleaseFlag;
use super::terminal::Terminal;

#[derive(Subcommand)]
#[command(defer = true)]
pub enum Command {
    #[command(flatten)]
    Inspection(InspectionCommand),
    #[command(flatten)]
    Program(ProgramCommand),
    #[command(flatten)]
    Project(ProjectCommand),
    #[command(hide = true, about = "Run a program in the interpreter")]
    Interpret {
        #[command(flatten)]
        entry: EntryArgument,
    },
}

impl Command {
    pub fn prompt() -> Self {
        Self::Program(ProgramCommand::Repl {
            root: None,
            release: ReleaseFlag::default(),
        })
    }

    pub fn execute(self, terminal: &mut Terminal) -> ExitStatus {
        match self {
            Command::Inspection(command) => command.execute(terminal),
            Command::Program(command) => command.execute(terminal),
            Command::Project(command) => command.execute(terminal),
            Command::Interpret { entry } => InterpretCommand::new(entry).run(terminal),
        }
    }
}
