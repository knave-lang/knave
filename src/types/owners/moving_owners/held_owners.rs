use std::rc::Rc;

use super::call_scope::{CallScope, ScopedValue};
use super::moving_owners::MovingOwners;
use super::owner_search::OwnerSearch;
use crate::core::BindingId;
use crate::types::ty::GenericId;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedProgram};

pub struct HeldOwners<'p> {
    program: &'p TypedProgram,
    moving: Vec<GenericId>,
    scope: Rc<CallScope<'p>>,
}

impl<'p> HeldOwners<'p> {
    pub fn in_function(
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

    pub fn are_in_binding(&self, binding: BindingId) -> bool {
        self.search().reaches_local(binding, &self.scope)
    }

    pub fn are_in_closure(&self, closure: &'p TypedExpr) -> bool {
        (self.search()).reaches_value(&ScopedValue::whole(closure, &self.scope))
    }

    fn search(&self) -> OwnerSearch<'_, 'p> {
        OwnerSearch::new(self.program, &self.moving)
    }
}
