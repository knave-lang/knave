use super::implementor::Implementor;
use super::selection::{ImplementorMatch, Selection};
use crate::types::ty::{Bound, Type};

pub struct FittingRow {
    pub implementor: Implementor,
    pub argument: Type,
}

impl FittingRow {
    pub fn of(implementor: &Implementor, bound: &Bound, target: &Type) -> Option<Self> {
        match ImplementorMatch::settle(implementor, bound, target)? {
            Selection::Implemented {
                argument: Some(argument),
                ..
            } => Some(Self {
                implementor: implementor.clone(),
                argument,
            }),
            Selection::Implemented { argument: None, .. }
            | Selection::Undecided
            | Selection::Missing => None,
        }
    }
}
