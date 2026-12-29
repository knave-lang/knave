use super::evaluation::Evaluation;
use super::frame::Frame;
use super::function::Function;
use super::linked_program::LinkedProgram;
use super::natives::Native;
use super::panic::Panic;
use super::program_calls::ProgramCalls;
use super::program_output::ProgramOutput;
use super::value::{CapturedCell, Value};

pub struct Machine<'r> {
    program: &'r LinkedProgram,
    constants: Vec<Option<Value>>,
    output: &'r mut dyn ProgramOutput,
}

impl<'r> Machine<'r> {
    pub fn new(program: &'r LinkedProgram, output: &'r mut dyn ProgramOutput) -> Self {
        Self {
            program,
            constants: program.constants.iter().map(|_| None).collect(),
            output,
        }
    }

    pub fn run(&mut self) -> Result<(), Panic> {
        self.call_function(self.program.entry, Vec::new(), &[])
            .map(|_| ())
    }

    fn evaluate(&mut self, function: &'r Function, frame: Frame) -> Result<Value, Panic> {
        Evaluation::new(self, frame).returned_by(function)
    }
}

impl ProgramCalls for Machine<'_> {
    fn call_function(
        &mut self,
        function: usize,
        arguments: Vec<Value>,
        captured: &[CapturedCell],
    ) -> Result<Value, Panic> {
        let function = &self.program.functions[function];
        let mut frame = Frame::new(function.slots).capturing(captured);
        frame.bind_parameters(arguments);
        self.evaluate(function, frame)
    }

    fn constant(&mut self, constant: usize) -> Result<Value, Panic> {
        if let Some(value) = &self.constants[constant] {
            return Ok(value.clone());
        }
        let definition = &self.program.constants[constant];
        let value = self.evaluate(definition, Frame::new(definition.slots))?;
        self.constants[constant] = Some(value.clone());
        Ok(value)
    }

    fn call_native(&mut self, native: &Native, arguments: Vec<Value>) -> Result<Value, Panic> {
        native.call(arguments, self.output)
    }
}
