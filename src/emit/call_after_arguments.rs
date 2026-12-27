use super::argument_block::ArgumentBlock;
use super::early_argument::EarlyArgument;
use super::fragment::Code;
use super::locals::LocalNames;
use super::preceded_code::PrecededCode;
use crate::core::RustTemplate;
use crate::ownership::ConflictingArguments;
use crate::source::Span;
use crate::types::{PassedCall, TypedArgument, TypedExpr};

pub(super) trait ArgumentWriter {
    fn locals(&mut self) -> &mut LocalNames;

    fn argument_in_the_call(&mut self, call: PassedCall, position: usize) -> Code;

    fn argument_before_the_call(&mut self, call: PassedCall, position: usize) -> PrecededCode;

    fn argument_before_a_template(&mut self, bound: &TypedArgument) -> PrecededCode;

    fn call_code(&mut self, callee: &TypedExpr, arguments: Vec<Code>) -> Code;

    fn template_call_of(&mut self, call: PassedCall, template: &RustTemplate, span: Span) -> Code;
}

pub(super) struct CallAfterArguments<'w, 'c> {
    writer: &'w mut dyn ArgumentWriter,
    call: PassedCall<'c>,
    block: ArgumentBlock,
}

impl<'w, 'c> CallAfterArguments<'w, 'c> {
    pub(super) fn new(writer: &'w mut dyn ArgumentWriter, call: PassedCall<'c>) -> Self {
        Self {
            writer,
            call,
            block: ArgumentBlock::default(),
        }
    }

    pub(super) fn code(mut self, last: usize) -> Code {
        self.writer.locals().enter();
        let conflicts = ConflictingArguments::of(self.call);
        let codes = (0..self.call.arguments.len())
            .map(|position| {
                if position > last || conflicts.stays_in_the_call(position) {
                    self.writer.argument_in_the_call(self.call, position)
                } else {
                    let value = self.writer.argument_before_the_call(self.call, position);
                    Code::atom(self.bind(position, value))
                }
            })
            .collect();
        let call = self.writer.call_code(self.call.callee, codes);
        self.closed_by(call)
    }

    pub(super) fn template_code(
        mut self,
        template: &RustTemplate,
        early: &[usize],
        span: Span,
    ) -> Code {
        self.writer.locals().enter();
        let mut arguments = self.call.arguments.to_vec();
        for &position in early {
            let argument = EarlyArgument::new(&self.call.arguments[position]);
            let value = self.writer.argument_before_a_template(&argument.bound());
            let temporary = self.bind(position, value);
            arguments[position] = argument.named(&temporary, template);
        }
        let call = PassedCall {
            callee: self.call.callee,
            arguments: &arguments,
        };
        let call = self.writer.template_call_of(call, template, span);
        self.closed_by(call)
    }

    fn bind(&mut self, position: usize, value: PrecededCode) -> String {
        let temporary = self
            .writer
            .locals()
            .temporary(&ArgumentBlock::temporary_base(position));
        self.block.bind(&temporary, value);
        temporary
    }

    fn closed_by(self, call: Code) -> Code {
        self.writer.locals().leave();
        self.block.ending_with(call)
    }
}
