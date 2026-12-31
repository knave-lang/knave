use rustc_hash::FxHashSet;

use super::error_reach::ErrorReach;
use crate::core::BindingId;
use crate::types::ty::TypeVar;
use crate::types::unification::TypeVariables;

pub(in crate::types) struct ErrorExplanation<'e> {
    reach: &'e ErrorReach<'e>,
    shared: FxHashSet<TypeVar>,
    variables: TypeVariables<'e>,
}

impl<'e> ErrorExplanation<'e> {
    pub(in crate::types) fn new(
        reach: &'e ErrorReach<'e>,
        shared: FxHashSet<TypeVar>,
        variables: TypeVariables<'e>,
    ) -> Self {
        Self {
            reach,
            shared,
            variables,
        }
    }

    pub(in crate::types) fn explains(&self, definition: BindingId, open_vars: &[TypeVar]) -> bool {
        self.reach.covers(definition) || open_vars.iter().any(|var| self.is_shared(*var))
    }

    fn is_shared(&self, var: TypeVar) -> bool {
        let roots = self.variables.open_roots(var);
        roots.iter().any(|root| self.shared.contains(root))
    }
}
