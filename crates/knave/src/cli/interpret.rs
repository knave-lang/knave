use super::entry_argument::EntryArgument;
use super::entry_span::EntrySpan;
use super::exit_status::ExitStatus;
use super::interpreted_output::InterpretedOutput;
use super::standard_error::StandardError;
use super::terminal::Terminal;
use crate::diagnostic::Diagnostics;
use crate::ownership::EnforcedOwnership;
use crate::run::{LinkedProgram, Machine, Panic, ProgramLinker};
use crate::types::TypedProgram;

pub struct InterpretCommand {
    entry: EntryArgument,
}

impl InterpretCommand {
    const PANIC_CODE: u8 = 101;

    pub fn new(entry: EntryArgument) -> Self {
        Self { entry }
    }

    pub fn run(self, terminal: &mut Terminal) -> ExitStatus {
        let linked = (self.entry.locate(terminal))
            .and_then(|program| terminal.check_file::<EnforcedOwnership>(program.file()))
            .and_then(|program| Self::linked(&program, terminal));
        match linked {
            Ok(program) => Self::interpret(&program, terminal),
            Err(status) => status,
        }
    }

    fn linked(program: &TypedProgram, terminal: &Terminal) -> Result<LinkedProgram, ExitStatus> {
        ProgramLinker::new(program)
            .link(EntrySpan::start())
            .map_err(|refusal| (terminal.source_report()).report(&Diagnostics::from(refusal)))
    }

    fn interpret(program: &LinkedProgram, terminal: &Terminal) -> ExitStatus {
        match Machine::new(program, &mut InterpretedOutput).run() {
            Ok(()) => ExitStatus::Success,
            Err(panic) => Self::report(&panic, terminal),
        }
    }

    fn report(panic: &Panic, terminal: &Terminal) -> ExitStatus {
        let sources = terminal.source_report().sources();
        let place = (panic.call())
            .map(|call| sources.locations().named(call))
            .unwrap_or_default();
        StandardError::write_line(format_args!(
            "thread 'main' panicked at {place}:\n{}",
            panic.message()
        ));
        ExitStatus::Program(Self::PANIC_CODE)
    }
}
