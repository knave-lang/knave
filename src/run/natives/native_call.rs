use super::format_text::FormatText;
use crate::run::panic::Panic;
use crate::run::program_output::ProgramOutput;
use crate::run::value::Value;

pub type NativeFunction = fn(&mut NativeCall<'_>) -> Result<Value, Panic>;

#[derive(Clone)]
pub struct Native {
    function: NativeFunction,
    text: FormatText,
}

pub struct NativeCall<'c> {
    pub text: &'c FormatText,
    pub arguments: Vec<Value>,
    pub output: &'c mut dyn ProgramOutput,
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
            arguments: (arguments.into_iter())
                .map(Value::through_references)
                .collect(),
            output,
        })
    }
}
