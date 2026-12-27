use crate::core::ReferenceKind;
use crate::types::changed_root::ChangedRoot;
use crate::types::definition_table::DefinitionTable;
use crate::types::passing::{ArgumentBorrow, ParameterModes, PassedCall};
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct ChangedArguments<'m> {
    modes: &'m ParameterModes,
}

impl<'m> ChangedArguments<'m> {
    pub fn new(modes: &'m ParameterModes) -> Self {
        Self { modes }
    }

    pub fn places_changed_by<'e>(&self, expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => vec![place],
            _ => (PassedCall::of(expr).into_iter())
                .flat_map(|call| self.of(call))
                .map(|(_, place)| place)
                .collect(),
        }
    }

    pub fn of<'e>(&self, call: PassedCall<'e>) -> Vec<(usize, &'e TypedExpr)> {
        (call.arguments.iter().enumerate())
            .filter(|(position, argument)| self.is_changed(call.callee, *position, argument))
            .map(|(position, argument)| (position, Self::place_of(argument)))
            .collect()
    }

    pub(super) fn place_of(argument: &TypedArgument) -> &TypedExpr {
        ChangedRoot::written_loan(&argument.value).unwrap_or(&argument.value)
    }

    fn is_changed(&self, callee: &TypedExpr, position: usize, argument: &TypedArgument) -> bool {
        let parameters = callee.ty.parameters().unwrap_or_default();
        argument.borrow == Borrow::Mutable
            || matches!(parameters.get(position), Some(Type::Mut(..)))
            || self.infers_a_change(callee, position)
                && ArgumentBorrow::new(argument).is_changed_by_a_mut_parameter()
    }

    fn infers_a_change(&self, callee: &TypedExpr, position: usize) -> bool {
        DefinitionTable::called_global(callee)
            .is_some_and(|function| self.modes.change_at(function, position))
    }
}
