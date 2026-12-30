use super::placement::{ArgumentPlacement, ArgumentPlacements, CallScope};
use super::trait_method_callee::TraitMethodCallee;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedLambda};

pub enum CallForm<'e, T> {
    InlinedLiteral(&'e TypedLambda),
    TraitMethod(BindingId),
    Template(T),
    BlockOfArguments(Vec<ArgumentPlacement>),
    Plain,
}

impl<'e, T> CallForm<'e, T> {
    pub(super) fn of<'p>(
        scope: &dyn CallScope<'p>,
        call: PassedCall<'e>,
        template_of: impl FnOnce(&'e TypedExpr) -> Option<T>,
    ) -> Self {
        if let Some(lambda) = TypedLambda::inlinable_literal(call.callee) {
            return Self::InlinedLiteral(lambda);
        }
        if let Some(method) = TraitMethodCallee::method(scope.program(), call.callee) {
            return Self::TraitMethod(method);
        }
        if let Some(template) = template_of(call.callee) {
            return Self::Template(template);
        }
        (ArgumentPlacements::within(scope).of(call)).map_or(Self::Plain, Self::BlockOfArguments)
    }
}
