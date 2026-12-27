use super::parameter_ties::ParameterTies;
use super::stored_arguments::{Store, StoredArguments};
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CalleeTies<'c> {
    ties: &'c dyn ParameterTies,
    callee: &'c TypedExpr,
    known_function: Option<BindingId>,
}

impl<'c> CalleeTies<'c> {
    pub(super) fn of(ties: &'c dyn ParameterTies, callee: &'c TypedExpr) -> Self {
        let known_function = match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) if ties.know(function) => {
                Some(function)
            }
            _ => None,
        };
        Self {
            ties,
            callee,
            known_function,
        }
    }

    pub(super) fn may_return(&self, position: usize) -> bool {
        self.known_function
            .is_none_or(|function| self.ties.may_return(function, position))
    }

    pub(super) fn lends_content_alone(&self, position: usize) -> bool {
        self.known_function
            .is_some_and(|function| self.ties.lends_content_alone(function, position))
    }

    pub(super) fn stores(&self) -> Vec<Store> {
        match self.known_function {
            Some(function) => self.ties.stores_of(function),
            None => StoredArguments::of(&self.callee.ty).stores(self.ties.program()),
        }
    }
}
