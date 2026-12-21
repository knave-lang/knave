use super::implementor::Implementor;
use super::selection::ImplementorMatch;
use crate::types::ty::{Bound, Type};

pub struct FittingRow {
    pub implementor: Implementor,
    pub argument: Type,
}

impl FittingRow {
    pub fn of(implementor: &Implementor, bound: &Bound, target: &Type) -> Option<Self> {
        Some(Self {
            argument: ImplementorMatch::settled_argument_of(implementor, bound, target)?,
            implementor: implementor.clone(),
        })
    }
}
