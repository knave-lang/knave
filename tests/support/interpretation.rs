use std::fmt::Write;
use std::io;

use knave::diagnostic::{Diagnostic, Diagnostics};
use knave::run::{Machine, Panic, ProgramLinker, ProgramOutput};
use knave::source::{SourceMap, Span};
use knave::types::TypedProgram;

pub struct Interpretation<'s> {
    sources: &'s SourceMap,
    entry: Span,
}

#[derive(Default)]
struct WrittenOutput {
    output: String,
    error: String,
}

impl ProgramOutput for WrittenOutput {
    fn write_output(&mut self, text: &str) -> io::Result<()> {
        self.output.push_str(text);
        Ok(())
    }

    fn write_error(&mut self, text: &str) -> io::Result<()> {
        self.error.push_str(text);
        Ok(())
    }
}

impl<'s> Interpretation<'s> {
    pub fn new(sources: &'s SourceMap, entry: Span) -> Self {
        Self { sources, entry }
    }

    pub fn report(&self, program: &TypedProgram) -> Result<String, Diagnostics> {
        let linked = ProgramLinker::new(program)
            .link(self.entry)
            .map_err(<Diagnostics as From<Diagnostic>>::from)?;
        let mut written = WrittenOutput::default();
        let ended = Machine::new(&linked, &mut written).run();
        let mut report = written.output;
        if !written.error.is_empty() {
            write!(report, "stderr:\n{}", written.error).expect("a string takes text");
        }
        if let Err(panic) = ended {
            writeln!(report, "{}", self.panic_line(&panic)).expect("a string takes text");
        }
        Ok(report)
    }

    fn panic_line(&self, panic: &Panic) -> String {
        let place = (panic.call()).map(|call| self.sources.locations().named(call));
        format!("panic at {place:?}: {}", panic.message())
    }
}
