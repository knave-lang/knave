use super::argument_bindings::ArgumentBindings;
use super::argument_list::ArgumentList;
use super::atomic_code::AtomicCode;
use super::early_arguments::EarlyArguments;
use super::fragment::{Code, Precedence};
use super::receiver_layers::ReceiverLayers;
use super::receiver_place::ReceiverPlace;
use super::trait_arguments::TraitArguments;
use super::trait_call_form::TraitCallForm;
use super::trait_call_writer::TraitCallWriter;
use super::trait_method::TraitMethod;
use super::trait_paths::TraitPaths;
use super::trait_receiver::{PathReceiver, TraitReceiver};
use crate::types::{PassedCall, Type, TypedArgument, TypedProgram, WrittenBorrows};

pub(super) struct TraitCall<'w, 'a> {
    writer: &'w mut dyn TraitCallWriter,
    paths: TraitPaths<'a>,
    method: TraitMethod<'a>,
}

impl<'w, 'a> TraitCall<'w, 'a> {
    pub(super) fn new(
        writer: &'w mut dyn TraitCallWriter,
        paths: TraitPaths<'a>,
        method: TraitMethod<'a>,
    ) -> Self {
        Self {
            writer,
            paths,
            method,
        }
    }

    pub(super) fn code(self, program: &TypedProgram, call: PassedCall) -> Code {
        let (form, early) = self.arranged(program, call);
        let callee = self.callee(form, call.arguments);
        let mut arguments = TraitArguments::new(program, self.writer, form);
        ArgumentBindings::of(&early, call, &mut arguments).around(|passed| match form {
            TraitCallForm::Method(_) => Self::method_call(callee, passed),
            _ => ArgumentList::of(passed).after(callee),
        })
    }

    fn arranged(
        &self,
        program: &TypedProgram,
        call: PassedCall,
    ) -> (TraitCallForm, EarlyArguments) {
        let form = self.form(program, call.arguments);
        let early = EarlyArguments::of_trait_call(program, call, form.receiver_loan());
        if early.part_a_function_from_its_locals(program, call)
            && self.may_leave_out_its_trait(program, call.arguments)
        {
            (
                form.lending_a_changed_receiver_last(),
                EarlyArguments::none(),
            )
        } else {
            (form, early)
        }
    }

    fn may_leave_out_its_trait(&self, program: &TypedProgram, arguments: &[TypedArgument]) -> bool {
        self.method.info().receiver.is_some()
            && !(self.receiver(program)).must_name_its_trait(Self::implementor(arguments))
    }

    fn form(&self, program: &TypedProgram, arguments: &[TypedArgument]) -> TraitCallForm {
        let Some(kind) = self.method.info().receiver else {
            return TraitCallForm::Function;
        };
        let implementor = Self::implementor(arguments);
        let Some(path_receiver) = self.receiver(program).in_path_call(implementor) else {
            return TraitCallForm::Method(kind);
        };
        let place = ReceiverPlace::of(program, self.writer, &arguments[0].value);
        TraitCallForm::naming_the_trait(kind, path_receiver, &place)
    }

    fn implementor(arguments: &[TypedArgument]) -> &Type {
        ReceiverLayers::of(&arguments[0].value.ty).implementor()
    }

    fn receiver<'p>(&'p self, program: &'p TypedProgram) -> TraitReceiver<'p> {
        TraitReceiver::new(program, &self.method, self.paths.scope())
    }

    fn callee(&self, form: TraitCallForm, arguments: &[TypedArgument]) -> Code {
        let method = self.method.rust_name();
        let path = || self.paths.unhidden_name(self.method.info());
        Code::atom(match form {
            TraitCallForm::Method(_) => format!(".{method}"),
            TraitCallForm::LayeredPath(PathReceiver::Implementor) => {
                let receiver = WrittenBorrows::beneath_every_layer(&arguments[0].value);
                let implementor = ReceiverLayers::of(&receiver.ty).implementor();
                let implementation = self.writer.implementation_path(implementor, &path());
                format!("{implementation}::{method}")
            }
            _ => format!("{}::{method}", path()),
        })
    }

    fn method_call(method: Code, mut passed: Vec<Code>) -> Code {
        let receiver = AtomicCode::of(passed.remove(0));
        let call = ArgumentList::of(passed).after(method);
        Code::joined_outside_delimiters(vec![receiver, call], Precedence::Atom)
    }
}
