use std::borrow::Cow;

use super::argument_list::ArgumentList;
use super::argument_role::ArgumentRole;
use super::argument_scope::ArgumentScope;
use super::atomic_code::AtomicCode;
use super::early_arguments::EarlyArguments;
use super::fragment::{Code, Precedence};
use super::placed_arguments::PlacedArguments;
use super::preceded_code::PrecededCode;
use super::prefixed_code::PrefixedCode;
use super::receiver_layers::ReceiverLayers;
use super::receiver_place::ReceiverPlace;
use super::trait_method::TraitMethod;
use super::trait_paths::TraitPaths;
use super::trait_receiver::{PathReceiver, TraitReceiver};
use super::type_context::TypeContext;
use crate::core::ReferenceKind;
use crate::types::{
    ChangedRoot, PassedCall, ReceiverKind, Type, TypedArgument, TypedExpr, TypedProgram,
};

pub(super) trait TraitCallWriter {
    fn indexes_in_place(&self, value: &TypedExpr) -> bool;

    fn receiver_place(&mut self, value: &TypedExpr) -> Code;

    fn trait_call_argument(
        &mut self,
        argument: &TypedArgument,
        context: TypeContext,
        role: ArgumentRole,
    ) -> Code;

    fn preceded_argument(&mut self, argument: &TypedArgument) -> PrecededCode;

    fn argument_name(&mut self, position: usize) -> String;

    fn implementation_path(&self, implementor: &Type, trait_path: &str) -> String;
}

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

    pub(super) fn code(
        mut self,
        program: &TypedProgram,
        call: PassedCall,
        last_conflict: Option<usize>,
    ) -> Code {
        let Some(kind) = self.method.info().receiver else {
            let path = self.paths.path(self.method.info());
            let arguments = self.coerced(call.arguments);
            return self.applied(&path, arguments);
        };
        let (receiver, rest) =
            (call.arguments.split_first()).expect("a receiver method has a receiver argument");
        let implementor = ReceiverLayers::of(&receiver.value.ty).implementor();
        let Some(path_receiver) =
            TraitReceiver::new(program, &self.method, self.paths.scope()).in_path_call(implementor)
        else {
            return self.method_call(receiver, rest, kind);
        };
        let place = ReceiverPlace::of(program, &receiver.value);
        match kind {
            ReceiverKind::Owned => {
                let owned = self.owned(receiver);
                self.path_call(&self.path(), (owned, rest))
            }
            ReceiverKind::Shared => {
                let (path, lent) = self.lent(&place, path_receiver);
                self.path_call(&path, (lent, rest))
            }
            ReceiverKind::Mutable => {
                let lent = self.borrowed(&place, ReferenceKind::Mutable, path_receiver);
                let root = match path_receiver {
                    PathReceiver::Implementor => ChangedRoot::of_new_loan(receiver),
                    PathReceiver::BoxedObject => ChangedRoot::of_argument(receiver),
                };
                let early =
                    EarlyArguments::of(program, &PlacedArguments::new(call, root), last_conflict);
                self.changing_call(early, (lent, rest))
            }
        }
    }

    fn method_call(
        &mut self,
        receiver: &TypedArgument,
        rest: &[TypedArgument],
        kind: ReceiverKind,
    ) -> Code {
        let role = kind.into();
        let receiver = (self.writer).trait_call_argument(receiver, TypeContext::Unknown, role);
        let method = Code::atom(format!(".{}", self.method.rust_name()));
        let call = ArgumentList::of(self.coerced(rest)).after(method);
        Code::joined_outside_delimiters(vec![AtomicCode::of(receiver), call], Precedence::Atom)
    }

    fn path_call(&mut self, path: &str, (receiver, rest): (Code, &[TypedArgument])) -> Code {
        let mut arguments = vec![receiver];
        arguments.extend(self.coerced(rest));
        self.applied(path, arguments)
    }

    fn applied(&self, path: &str, arguments: Vec<Code>) -> Code {
        let callee = Code::atom(format!("{path}::{}", self.method.rust_name()));
        ArgumentList::of(arguments).after(callee)
    }

    fn path(&self) -> String {
        self.paths.unhidden_name(self.method.info())
    }

    fn owned(&mut self, receiver: &TypedArgument) -> Code {
        self.writer
            .trait_call_argument(receiver, TypeContext::Unknown, ArgumentRole::Ordinary)
    }

    fn lent(&mut self, place: &ReceiverPlace, path_receiver: PathReceiver) -> (String, Code) {
        let value = place.value();
        if self.writer.indexes_in_place(value) || !ReceiverLayers::of(&place.ty()).are_nested() {
            let borrowed = self.borrowed(place, ReferenceKind::Shared, path_receiver);
            return (self.path(), borrowed);
        }
        let receiver = self.writer.receiver_place(value);
        match path_receiver {
            PathReceiver::Implementor => {
                let implementor = ReceiverLayers::of(&value.ty).implementor();
                let path = self.writer.implementation_path(implementor, &self.path());
                (path, receiver)
            }
            PathReceiver::BoxedObject => {
                let object = ArgumentList::of(vec![receiver]);
                (self.path(), object.after(Code::atom("Box::as_ref")))
            }
        }
    }

    fn borrowed(
        &mut self,
        place: &ReceiverPlace,
        kind: ReferenceKind,
        path_receiver: PathReceiver,
    ) -> Code {
        let value = place.value();
        let ty = if self.writer.indexes_in_place(value) {
            Cow::Borrowed(place.element_type())
        } else {
            place.ty()
        };
        let prefix = ReceiverLayers::of(&ty).borrow(kind, path_receiver);
        PrefixedCode::of(&prefix, self.writer.receiver_place(value)).spanned(value.span)
    }

    fn changing_call(
        &mut self,
        early: Option<EarlyArguments>,
        passed: (Code, &[TypedArgument]),
    ) -> Code {
        match early {
            Some(early) => self.call_after(&early, passed),
            None => self.path_call(&self.path(), passed),
        }
    }

    fn call_after(
        &mut self,
        early: &EarlyArguments,
        (receiver, rest): (Code, &[TypedArgument]),
    ) -> Code {
        let mut bindings = Vec::new();
        let mut arguments = vec![receiver];
        for (position, argument) in (1..).zip(rest) {
            let Some(scope) = early.scope_of(position) else {
                arguments.push(self.coerced_argument(argument));
                continue;
            };
            let name = self.writer.argument_name(position);
            bindings.push((name.clone(), self.bound_argument(argument, scope)));
            arguments.push(Code::atom(name));
        }
        early.before(self.applied(&self.path(), arguments), bindings)
    }

    fn bound_argument(&mut self, argument: &TypedArgument, scope: ArgumentScope) -> PrecededCode {
        match scope {
            ArgumentScope::Block => self.writer.preceded_argument(argument),
            ArgumentScope::Match => PrecededCode::plain(self.coerced_argument(argument)),
        }
    }

    fn coerced(&mut self, arguments: &[TypedArgument]) -> Vec<Code> {
        (arguments.iter())
            .map(|argument| self.coerced_argument(argument))
            .collect()
    }

    fn coerced_argument(&mut self, argument: &TypedArgument) -> Code {
        self.writer
            .trait_call_argument(argument, TypeContext::Known, ArgumentRole::Coerced)
    }
}
