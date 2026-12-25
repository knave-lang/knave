use super::later_change_reads::LaterChangeReads;
use crate::source::Span;
use crate::types::TypedLambda;

#[derive(Clone, Copy)]
pub enum Returning<'p> {
    Function(&'p TypedLambda),
    Closure(&'p TypedLambda),
}

impl<'p> Returning<'p> {
    pub fn lambda(&self) -> &'p TypedLambda {
        match self {
            Self::Function(lambda) | Self::Closure(lambda) => lambda,
        }
    }

    pub fn reads_a_change_of(&self, closure: &TypedLambda, made: Span) -> bool {
        match self {
            // TODO rm-081d: report a function's read of a local that its returned closure changes.
            Self::Function(_) => false,
            Self::Closure(lambda) => {
                LaterChangeReads::within(&lambda.body).reads_a_change_of(closure, made)
            }
        }
    }
}
