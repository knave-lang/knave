use crate::types::{PassedCall, TypedArgument, TypedLambda};

pub(super) enum LendingClosureUse<'e> {
    Called(&'e TypedLambda, &'e [TypedArgument]),
    PassedToCall(&'e TypedLambda, PassedCall<'e>, usize),
    Returned(&'e TypedLambda),
    NeedsAnyLength(&'e TypedLambda),
    Held(&'e TypedLambda),
    HeldFunctionCalled(PassedCall<'e>),
}
