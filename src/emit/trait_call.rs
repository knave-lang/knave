use super::argument_list::ArgumentList;
use super::argument_role::ArgumentRole;
use super::atomic_code::AtomicCode;
use super::fragment::{Code, Precedence};
use super::indexed_element::IndexedElement;
use super::prefixed_code::PrefixedCode;
use super::trait_method::TraitMethod;
use super::trait_paths::TraitPaths;
use super::trait_receiver::{ReceiverSpelling, TraitReceiver};
use super::type_context::TypeContext;
use crate::core::BindingId;
use crate::types::{ReceiverKind, Type, TypedArgument, TypedExpr, TypedProgram};

pub(super) trait TraitCallWriter {
    fn indexes_in_place(&self, value: &TypedExpr) -> bool;

    fn indexed_place(&mut self, index: &TypedExpr) -> Code;

    fn trait_call_argument(
        &mut self,
        argument: &TypedArgument,
        context: TypeContext,
        role: ArgumentRole,
    ) -> Code;

    fn lent_argument(&mut self, parameter: &Type, argument: &TypedArgument) -> Option<Code>;
}

pub(super) struct TraitCall<'w, 'a> {
    writer: &'w mut dyn TraitCallWriter,
    paths: TraitPaths<'a>,
    method: BindingId,
    parameters: &'a [Type],
}

impl<'w, 'a> TraitCall<'w, 'a> {
    pub(super) fn new(
        writer: &'w mut dyn TraitCallWriter,
        paths: TraitPaths<'a>,
        (method, parameters): (BindingId, &'a [Type]),
    ) -> Self {
        Self {
            writer,
            paths,
            method,
            parameters,
        }
    }

    pub(super) fn code(mut self, program: &TypedProgram, arguments: &[TypedArgument]) -> Code {
        let method =
            TraitMethod::of(program, self.method).expect("a trait method call names a method");
        let name = method.rust_name();
        let Some(kind) = method.info().receiver else {
            let path = self.paths.path(method.info());
            return self.applied(format!("{path}::{name}"), Vec::new(), arguments);
        };
        let (receiver, rest) = arguments
            .split_first()
            .expect("a receiver method has a receiver argument");
        let trait_receiver = TraitReceiver::new(program, &method, self.paths.scope());
        match self.spelling(&trait_receiver, receiver, kind) {
            ReceiverSpelling::Method => {
                let receiver = AtomicCode::of(self.place(receiver, kind));
                let call = self.applied(format!(".{name}"), Vec::new(), rest);
                Code::joined_outside_delimiters(vec![receiver, call], Precedence::Atom)
            }
            ReceiverSpelling::TraitArgument { prefix } => {
                let element = self.writer.indexed_place(&receiver.value);
                let borrowed = PrefixedCode::of(&prefix, element).spanned(receiver.value.span);
                let path = self.paths.unhidden_name(method.info());
                self.applied(format!("{path}::{name}"), vec![borrowed], rest)
            }
        }
    }

    fn spelling(
        &self,
        trait_receiver: &TraitReceiver,
        receiver: &TypedArgument,
        kind: ReceiverKind,
    ) -> ReceiverSpelling {
        if kind == ReceiverKind::Shared && self.writer.indexes_in_place(&receiver.value) {
            trait_receiver.spelling_on(&IndexedElement::read_by(&receiver.value))
        } else {
            ReceiverSpelling::Method
        }
    }

    fn place(&mut self, receiver: &TypedArgument, kind: ReceiverKind) -> Code {
        self.writer
            .trait_call_argument(receiver, TypeContext::Unknown, kind.into())
    }

    fn applied(
        &mut self,
        callee: String,
        mut arguments: Vec<Code>,
        coerced: &[TypedArgument],
    ) -> Code {
        let receivers = self.parameters.len().saturating_sub(coerced.len());
        arguments.extend(
            (coerced.iter().enumerate())
                .map(|(position, argument)| self.coerced(receivers + position, argument)),
        );
        ArgumentList::of(arguments).after(Code::atom(callee))
    }

    fn coerced(&mut self, position: usize, argument: &TypedArgument) -> Code {
        (self.parameters.get(position))
            .and_then(|parameter| self.writer.lent_argument(parameter, argument))
            .unwrap_or_else(|| {
                self.writer
                    .trait_call_argument(argument, TypeContext::Known, ArgumentRole::Coerced)
            })
    }
}
