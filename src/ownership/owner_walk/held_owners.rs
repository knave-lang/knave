use std::rc::Rc;

use super::call_scope::{CallScope, ScopedValue};
use super::owner_search::OwnerSearch;
use crate::core::BindingId;
use crate::types::owners::MovingOwners;
use crate::types::{GenericId, TypedDefinition, TypedExpr, TypedProgram};

pub(in crate::ownership) struct HeldOwners<'p> {
    program: &'p TypedProgram,
    moving: Vec<GenericId>,
    scope: Rc<CallScope<'p>>,
}

impl<'p> HeldOwners<'p> {
    pub(in crate::ownership) fn in_function(
        program: &'p TypedProgram,
        function: &'p TypedDefinition,
        owners: &MovingOwners,
    ) -> Self {
        let params = function.scheme.params.iter().map(|param| param.id);
        Self {
            program,
            moving: params.filter(|param| owners.include(*param)).collect(),
            scope: CallScope::of(function),
        }
    }

    pub(in crate::ownership) fn are_in_binding(&self, binding: BindingId) -> bool {
        self.search().reaches_local(binding, &self.scope)
    }

    pub(in crate::ownership) fn are_in_closure(&self, closure: &'p TypedExpr) -> bool {
        (self.search()).reaches_value(&ScopedValue::whole(closure, &self.scope))
    }

    fn search(&self) -> OwnerSearch<'_, 'p> {
        OwnerSearch::new(self.program, &self.moving)
    }
}
