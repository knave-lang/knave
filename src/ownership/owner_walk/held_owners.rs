use std::rc::Rc;

use super::call_scope::{CallScope, ScopedValue};
use super::owner_search::OwnerSearch;
use super::yielded_closures::YieldedClosures;
use crate::core::BindingId;
use crate::ownership::held_closures::CallSignatures;
use crate::types::owners::MovingOwners;
use crate::types::{GenericId, TypedDefinition, TypedExpr, TypedProgram};

pub(super) struct HeldOwners<'p> {
    program: &'p TypedProgram,
    signatures: CallSignatures<'p>,
    moving: Vec<GenericId>,
    scope: Rc<CallScope<'p>>,
}

impl<'p> HeldOwners<'p> {
    pub(super) fn in_function(
        program: &'p TypedProgram,
        function: &'p TypedDefinition,
        owners: &MovingOwners,
    ) -> Self {
        let params = function.scheme.params.iter().map(|param| param.id);
        Self {
            program,
            signatures: CallSignatures::of(&program.modules, &program.templates.borrows),
            moving: params.filter(|param| owners.include(*param)).collect(),
            scope: CallScope::of(function),
        }
    }

    pub(super) fn are_in_binding(&self, binding: BindingId) -> bool {
        self.search().reaches_local(binding, &self.scope)
    }

    pub(super) fn are_in_closure(&self, closure: &'p TypedExpr) -> bool {
        (self.search()).reaches_value(&ScopedValue::whole(closure, &self.scope))
    }

    fn search(&self) -> OwnerSearch<'_, 'p> {
        OwnerSearch::new(
            YieldedClosures::new(self.program, &self.signatures),
            &self.moving,
        )
    }
}
