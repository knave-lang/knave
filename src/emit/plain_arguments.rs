use super::argument_writer::ArgumentWriter;
use super::call_arguments::CallArguments;
use super::fragment::Code;
use crate::types::{TypedArgument, TypedExpr};

pub(super) trait PlainCallWriter: ArgumentWriter {
    fn plain_call_argument(
        &mut self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedArgument,
    ) -> Code;
}

pub(super) struct PlainArguments<'w, 'c> {
    writer: &'w mut dyn PlainCallWriter,
    callee: &'c TypedExpr,
}

impl<'w, 'c> PlainArguments<'w, 'c> {
    pub(super) fn new(writer: &'w mut dyn PlainCallWriter, callee: &'c TypedExpr) -> Self {
        Self { writer, callee }
    }
}

impl CallArguments for PlainArguments<'_, '_> {
    fn writer(&mut self) -> &mut dyn ArgumentWriter {
        &mut *self.writer
    }

    fn in_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code {
        (self.writer).plain_call_argument(self.callee, position, argument)
    }

    fn before_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code {
        self.in_the_call(position, argument)
    }
}
