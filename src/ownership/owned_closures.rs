use super::bound_closure_kinds::BoundClosureKinds;
use super::moved_captures::MovedCaptures;
use super::owned_functions::OwnedFunctions;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Pipelines, Type, TypeDeclarations, TypedArgument, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedProgram,
};

pub(super) struct OwnedClosures<'a, 'k, 'p> {
    captures: MovedCaptures<'a>,
    pipelines: Pipelines<'a>,
    bound: &'k mut BoundClosureKinds<'p>,
}

impl<'a, 'k, 'p> OwnedClosures<'a, 'k, 'p> {
    pub(super) fn in_function(
        function: &TypedLambda,
        captures: MovedCaptures<'a>,
        program: &'p TypedProgram,
    ) -> BoundClosureKinds<'p> {
        let facts = &program.ownership;
        let mut bound = BoundClosureKinds::new(&facts.generic_results);
        OwnedFunctions::except(&facts.stored_function_parameters)
            .passed_to(function)
            .for_each(|parameter| bound.record_owned(parameter));
        let mut owned = OwnedClosures::new(captures, program.declarations.types(), &mut bound);
        for (binder, value) in function.body.let_bindings() {
            owned.record(binder.binding, value);
        }
        bound
    }

    pub(super) fn new(
        captures: MovedCaptures<'a>,
        types: &'a TypeDeclarations,
        bound: &'k mut BoundClosureKinds<'p>,
    ) -> Self {
        Self {
            captures,
            pipelines: Pipelines::new(types.rust_types()),
            bound,
        }
    }

    pub(super) fn record(&mut self, binding: BindingId, value: &TypedExpr) {
        if self.owns(value) {
            self.bound.record_owned(binding);
        }
        if self.returns_owned(value) {
            self.bound.record_maker(binding);
        }
    }

    fn returns_owned(&self, function: &TypedExpr) -> bool {
        match &function.kind {
            TypedExprKind::Fn(closure) => closure.body.tail().is_some_and(|tail| self.owns(tail)),
            TypedExprKind::Leaf(TypedLeaf::Local(other)) => self.bound.is_maker(*other),
            TypedExprKind::Leaf(TypedLeaf::Global(named)) => {
                Self::returns_a_function(&function.ty) && !self.bound.has_generic_result(*named)
            }
            _ => false,
        }
    }

    fn returns_a_function(function: &Type) -> bool {
        matches!(function, Type::Function(_, _, result) if matches!(**result, Type::Function(..)))
    }

    fn owns(&self, value: &TypedExpr) -> bool {
        if !self.pipelines.may_hold_a_closure(&value.ty) {
            return false;
        }
        match &value.kind {
            TypedExprKind::Fn(closure) => !self.captures.when_made(closure, self.bound).is_empty(),
            TypedExprKind::Leaf(TypedLeaf::Local(other)) => self.bound.is_owned(*other),
            TypedExprKind::Variant(_, payloads, _) => {
                payloads.iter().any(|payload| self.owns(payload))
            }
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(|result| self.owns(result))
            }
            _ => PassedCall::of(value).is_some_and(|call| self.returns_owned_from(call, &value.ty)),
        }
    }

    fn returns_owned_from(&self, call: PassedCall, result: &Type) -> bool {
        self.returns_owned(call.callee)
            || (Self::is_named(call.callee) && self.any_kept(call.arguments, result))
    }

    fn is_named(callee: &TypedExpr) -> bool {
        matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_))
        )
    }

    fn any_kept(&self, arguments: &[TypedArgument], result: &Type) -> bool {
        arguments
            .iter()
            .map(|argument| &argument.value)
            .any(|argument| self.returns_owned(argument) || self.keeps(argument, result))
    }

    fn keeps(&self, argument: &TypedExpr, result: &Type) -> bool {
        let may_hold = !matches!(argument.ty, Type::Function(..)) || result.contains(&argument.ty);
        may_hold && self.owns(argument)
    }
}
