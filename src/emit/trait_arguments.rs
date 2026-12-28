use super::argument_list::ArgumentList;
use super::argument_role::ArgumentRole;
use super::argument_writer::ArgumentWriter;
use super::call_arguments::CallArguments;
use super::fragment::Code;
use super::function_holder::FunctionHolder;
use super::given_function::GivenFunction;
use super::preceded_function::PrecededFunction;
use super::prefixed_code::PrefixedCode;
use super::receiver_place::ReceiverPlace;
use super::trait_call_form::TraitCallForm;
use super::trait_call_writer::TraitCallWriter;
use super::trait_receiver::PathReceiver;
use super::type_context::TypeContext;
use crate::core::ReferenceKind;
use crate::types::{TypedArgument, TypedExpr, TypedProgram, WrittenBorrows};

pub(super) struct TraitArguments<'w, 'p> {
    program: &'p TypedProgram,
    writer: &'w mut dyn TraitCallWriter,
    form: TraitCallForm,
}

impl CallArguments for TraitArguments<'_, '_> {
    fn writer(&mut self) -> &mut dyn ArgumentWriter {
        &mut *self.writer
    }

    fn function_after_statements<'e>(&self, value: &'e TypedExpr) -> Option<PrecededFunction<'e>> {
        GivenFunction::new(self.program).after_statements(value)
    }

    fn in_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code {
        match self.form {
            TraitCallForm::Method(kind) if position == 0 => {
                (self.writer).trait_call_argument(argument, TypeContext::Unknown, kind.into())
            }
            _ => self.before_the_call(position, argument),
        }
    }

    fn before_the_call(&mut self, position: usize, argument: &TypedArgument) -> Code {
        match self.form {
            TraitCallForm::Function => self.coerced(argument),
            _ if position > 0 => self.coerced(argument),
            TraitCallForm::Method(_) | TraitCallForm::OwnedPath => self.passed_whole(argument),
            TraitCallForm::BorrowedPath(kind, receiver) => self.borrowed(argument, kind, receiver),
            TraitCallForm::LayeredPath(receiver) => self.layered(argument, receiver),
        }
    }

    fn holder_type(&mut self, holder: &FunctionHolder) -> Option<String> {
        match self.form {
            TraitCallForm::Function => self.writer.holder_type(holder),
            _ if holder.position() > 0 => self.writer.holder_type(holder),
            _ => None,
        }
    }
}

impl<'w, 'p> TraitArguments<'w, 'p> {
    pub(super) fn new(
        program: &'p TypedProgram,
        writer: &'w mut dyn TraitCallWriter,
        form: TraitCallForm,
    ) -> Self {
        Self {
            program,
            writer,
            form,
        }
    }

    fn coerced(&mut self, argument: &TypedArgument) -> Code {
        self.writer
            .trait_call_argument(argument, TypeContext::Known, ArgumentRole::Coerced)
    }

    fn passed_whole(&mut self, receiver: &TypedArgument) -> Code {
        self.writer
            .trait_call_argument(receiver, TypeContext::Unknown, ArgumentRole::Ordinary)
    }

    fn borrowed(
        &mut self,
        receiver: &TypedArgument,
        kind: ReferenceKind,
        path_receiver: PathReceiver,
    ) -> Code {
        let place = ReceiverPlace::of(self.program, self.writer, &receiver.value);
        let prefix = place.layers().borrow(kind, path_receiver);
        let value = place.value();
        PrefixedCode::of(&prefix, self.writer.receiver_place(value)).spanned(value.span)
    }

    fn layered(&mut self, receiver: &TypedArgument, path_receiver: PathReceiver) -> Code {
        let place = WrittenBorrows::beneath_every_layer(&receiver.value);
        let place = self.writer.receiver_place(place);
        match path_receiver {
            PathReceiver::Implementor => place,
            PathReceiver::BoxedObject => {
                ArgumentList::of(vec![place]).after(Code::atom("Box::as_ref"))
            }
        }
    }
}
