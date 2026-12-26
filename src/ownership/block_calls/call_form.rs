use crate::core::BindingId;
use crate::types::TypedLambda;

pub enum CallForm<'e, T> {
    InlinedLiteral(&'e TypedLambda),
    TraitMethod(BindingId),
    Template(T),
    BlockOfArguments { last: usize },
    Plain,
}
