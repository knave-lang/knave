use super::format_text::FormatText;
use super::native_call::{NativeCall, NativeFunction};
use crate::run::panic::Panic;
use crate::run::program_output::ProgramOutput;
use crate::run::value::Value;

#[derive(Clone)]
pub struct Native {
    function: NativeFunction,
    text: FormatText,
}

impl Native {
    pub fn new(function: NativeFunction, text: FormatText) -> Self {
        Self { function, text }
    }

    pub fn call(
        &self,
        arguments: Vec<Value>,
        output: &mut dyn ProgramOutput,
    ) -> Result<Value, Panic> {
        (self.function)(&mut NativeCall {
            text: &self.text,
            arguments,
            output,
        })
    }
}
