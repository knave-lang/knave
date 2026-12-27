use super::later_change_reads::LaterChangeReads;
use super::loans::OuterUses;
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

    pub fn later_change_reads<'a>(&self, outer_uses: &'a OuterUses) -> Option<LaterChangeReads<'a>>
    where
        'p: 'a,
    {
        match self {
            // TODO rm-081d: report a function's read of a local that its returned closure changes.
            Self::Function(_) => None,
            Self::Closure(lambda) => Some(LaterChangeReads::of(lambda, outer_uses)),
        }
    }
}
