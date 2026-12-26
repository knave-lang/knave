use std::io;

pub trait ProgramOutput {
    fn write_output(&mut self, text: &str) -> io::Result<()>;
    fn write_error(&mut self, text: &str) -> io::Result<()>;
}
