use super::conflicting_arguments::ConflictingArguments;
use super::trait_method_callee::TraitMethodCallee;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedLambda, TypedProgram};

pub enum CallForm<'e, T> {
    InlinedLiteral(&'e TypedLambda),
    TraitMethod(BindingId),
    Template(T),
    BlockOfArguments { last: usize },
    Plain,
}

impl<'e, T> CallForm<'e, T> {
    pub(super) fn of(
        (program, call): (&TypedProgram, PassedCall<'e>),
        template_of: impl FnOnce(&'e TypedExpr) -> Option<T>,
        is_mutable: impl Fn(BindingId) -> bool,
    ) -> Self {
        if let Some(lambda) = TypedLambda::inlinable_literal(call.callee) {
            return Self::InlinedLiteral(lambda);
        }
        if let Some(method) = TraitMethodCallee::method(program, call.callee) {
            return Self::TraitMethod(method);
        }
        if let Some(template) = template_of(call.callee) {
            return Self::Template(template);
        }
        match ConflictingArguments::of(call).last(is_mutable) {
            Some(last) => Self::BlockOfArguments { last },
            None => Self::Plain,
        }
    }
}
