use crate::core::BindingId;
use crate::types::typed::{TypedArgument, TypedLambda};

pub struct CalledFunction<'p, 'e> {
    pub function: BindingId,
    pub lambda: &'p TypedLambda,
    pub arguments: &'e [TypedArgument],
}
