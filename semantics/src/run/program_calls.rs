use super::natives::Native;
use super::panic::Panic;
use super::value::{CapturedCell, Value};

pub trait ProgramCalls {
    fn call_function(
        &mut self,
        function: usize,
        arguments: Vec<Value>,
        captured: &[CapturedCell],
    ) -> Result<Value, Panic>;
    fn call_native(&mut self, native: &Native, arguments: Vec<Value>) -> Result<Value, Panic>;
    fn constant(&mut self, constant: usize) -> Result<Value, Panic>;
}
