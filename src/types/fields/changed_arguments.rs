use crate::types::changed_root::ChangedRoot;
use crate::types::definition_table::DefinitionTable;
use crate::types::passing::{ArgumentBorrow, ParameterModes, PassedCall};
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub(super) struct ChangedArguments<'m> {
    modes: &'m ParameterModes,
}

impl<'m> ChangedArguments<'m> {
    pub(super) fn new(modes: &'m ParameterModes) -> Self {
        Self { modes }
    }

    pub(super) fn of<'e>(&self, call: PassedCall<'e>) -> Vec<(usize, &'e TypedExpr)> {
        let place = |value| ChangedRoot::written_loan(value).unwrap_or(value);
        (call.arguments.iter().enumerate())
            .filter(|(position, argument)| self.is_changed(call.callee, *position, argument))
            .map(|(position, argument)| (position, place(&argument.value)))
            .collect()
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
