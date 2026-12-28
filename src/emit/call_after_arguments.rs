use std::rc::Rc;

use super::argument_block::ArgumentBlock;
use super::fragment::Code;
use super::locals::LocalNames;
use super::preceded_code::PrecededCode;
use crate::core::RustTemplate;
use crate::ownership::{ConflictingArguments, PassedValue};
use crate::source::Span;
use crate::types::{Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) trait ArgumentWriter {
    fn locals(&mut self) -> &mut LocalNames;

    fn argument_in_the_call(&mut self, call: PassedCall, position: usize) -> Code;

    fn argument_before_the_call(&mut self, call: PassedCall, position: usize) -> PrecededCode;

    fn written_type(&self, ty: &Type) -> String;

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
                    let temporary = self.temporary(position);
                    self.block.bind(&temporary, value);
                    Code::atom(temporary)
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
        self.block = ArgumentBlock::before_the_text(&template.template);
        self.writer.locals().enter();
        let mut arguments = self.call.arguments.to_vec();
        for &position in early {
            let argument = &self.call.arguments[position];
            let value = self.writer.argument_before_a_template(argument);
            let temporary = self.temporary(position);
            let written = self.writer.written_type(Self::passed_type(argument));
            self.block.bind(&format!("{temporary}: {written}"), value);
            arguments[position] = Self::named(argument, &temporary, template);
        }
        let call = PassedCall {
            callee: self.call.callee,
            arguments: &arguments,
        };
        let call = self.writer.template_call_of(call, template, span);
        self.closed_by(call)
    }

    fn named(argument: &TypedArgument, temporary: &str, template: &RustTemplate) -> TypedArgument {
        let name = RustTemplate {
            template: temporary.into(),
            clauses: Vec::new(),
            ..template.clone()
        };
        TypedArgument {
            value: TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::new(name))),
                ty: Self::passed_type(argument).clone(),
                span: argument.value.span,
            },
            borrow: Borrow::None,
        }
    }

    fn passed_type(argument: &TypedArgument) -> &Type {
        PassedValue::of(argument).ty().unwrap_or(&argument.value.ty)
    }

    fn temporary(&mut self, position: usize) -> String {
        self.block.temporary(self.writer.locals(), position)
    }

    fn closed_by(self, call: Code) -> Code {
        self.writer.locals().leave();
        self.block.ending_with(call, self.call.result())
    }
}
