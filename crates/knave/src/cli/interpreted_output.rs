use std::io::{self, Write};

use crate::run::ProgramOutput;

pub struct InterpretedOutput;

impl ProgramOutput for InterpretedOutput {
    fn write_output(&mut self, text: &str) -> io::Result<()> {
        io::stdout().write_all(text.as_bytes())
    }

    fn write_error(&mut self, text: &str) -> io::Result<()> {
        io::stderr().write_all(text.as_bytes())
    }
}
