use crate::core::BindingId;
use crate::types::TypedLambda;

pub enum CallForm<'e, T> {
    InlinedLiteral(&'e TypedLambda),
    TraitMethod {
        method: BindingId,
        last_conflict: Option<usize>,
    },
    Template(T),
    BlockOfArguments {
        last: usize,
    },
    Plain,
}
