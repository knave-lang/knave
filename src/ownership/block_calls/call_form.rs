use crate::core::BindingId;
use crate::types::TypedLambda;

pub enum CallForm<'e, T> {
    InlinedLiteral(&'e TypedLambda),
    TraitMethod(BindingId),
    Template(T),
    TemplateAfterArguments { template: T, early: Vec<usize> },
    BlockOfArguments { last: usize },
    Plain,
}
