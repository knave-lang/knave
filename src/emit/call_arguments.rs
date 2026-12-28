use super::argument_writer::ArgumentWriter;
use super::fragment::Code;
use super::function_holder::FunctionHolder;
use super::preceded_function::PrecededFunction;
use crate::types::{TypedArgument, TypedExpr};

pub(super) trait CallArguments {
    fn writer(&mut self) -> &mut dyn ArgumentWriter;

    fn function_after_statements<'e>(&self, value: &'e TypedExpr) -> Option<PrecededFunction<'e>>;

    fn in_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code;

    fn before_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code;

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String>;
}
