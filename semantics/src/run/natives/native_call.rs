use super::format_text::FormatText;
use crate::run::panic::Panic;
use crate::run::program_output::ProgramOutput;
use crate::run::value::Value;

pub type NativeFunction = fn(&mut NativeCall<'_>) -> Result<Value, Panic>;

pub struct NativeCall<'c> {
    pub text: &'c FormatText,
    pub arguments: Vec<Value>,
    pub output: &'c mut dyn ProgramOutput,
}
