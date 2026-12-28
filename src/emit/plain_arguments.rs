use super::argument_writer::ArgumentWriter;
use super::call_arguments::CallArguments;
use super::fragment::Code;
use super::function_holder::FunctionHolder;
use super::given_function::GivenFunction;
use super::preceded_function::PrecededFunction;
use crate::types::{TypedArgument, TypedExpr, TypedProgram};

pub(super) trait PlainCallWriter: ArgumentWriter {
    fn plain_call_argument(
        &mut self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> Code;

    fn loses_its_type_in_a_let(&mut self, holder: &FunctionHolder) -> bool;
}

pub(super) struct PlainArguments<'w, 'c> {
    program: &'c TypedProgram,
    writer: &'w mut dyn PlainCallWriter,
    callee: &'c TypedExpr,
}

impl<'w, 'c> PlainArguments<'w, 'c> {
    pub(super) fn new(
        program: &'c TypedProgram,
        writer: &'w mut dyn PlainCallWriter,
        callee: &'c TypedExpr,
    ) -> Self {
        Self {
            program,
            writer,
            callee,
        }
    }
}

impl CallArguments for PlainArguments<'_, '_> {
    fn writer(&mut self) -> &mut dyn ArgumentWriter {
        &mut *self.writer
    }

    fn function_after_statements<'e>(&self, value: &'e TypedExpr) -> Option<PrecededFunction<'e>> {
        GivenFunction::new(self.program).free_of_its_statements(value)
    }

    fn in_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code {
        (self.writer).plain_call_argument(self.callee, position, argument)
    }

    fn before_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code {
        self.in_the_call(position, argument)
    }

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String> {
        (self.writer)
            .loses_its_type_in_a_let(holder)
            .then(|| self.writer.holder_type(holder))?
    }
}
