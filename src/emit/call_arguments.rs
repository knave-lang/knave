use super::argument_writer::ArgumentWriter;
use super::fragment::Code;
use super::function_holder::FunctionHolder;
use crate::types::TypedArgument;

pub(super) trait CallArguments {
    fn writer(&mut self) -> &mut dyn ArgumentWriter;

    fn in_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code;

    fn before_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code;

    fn holder_type(&mut self, position: usize, holder: &FunctionHolder) -> Option<String>;
}
