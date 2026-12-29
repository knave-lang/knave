use super::implementor::Implementor;
use super::selection::ImplementorMatch;
use crate::types::ty::{Bound, Type};

pub struct FittingRow<'t> {
    pub implementor: &'t Implementor,
    pub argument: Type,
}

impl<'t> FittingRow<'t> {
    pub fn of(implementor: &'t Implementor, bound: &Bound, target: &Type) -> Option<Self> {
        Some(Self {
            argument: ImplementorMatch::settled_argument_of(implementor, bound, target)?,
            implementor,
        })
    }
}
