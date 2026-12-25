use std::rc::Rc;

use super::call_scope::{CallScope, ScopedClosure, ScopedValue};
use super::moving_owners::MovingOwners;
use super::yielded_closures::YieldedClosures;
use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedExpr, TypedProgram};

pub struct HeldOwners<'p> {
    moving: Vec<GenericId>,
    closures: YieldedClosures<'p>,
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
            moving: params.filter(|param| owners.include(*param)).collect(),
            closures: YieldedClosures::new(program),
            scope: CallScope::of(function),
        }
    }

    pub fn are_in_binding(&self, binding: BindingId) -> bool {
        self.are_in_local(binding, &self.scope)
    }

    pub fn are_in_value(&self, value: &'p TypedExpr) -> bool {
        let value = ScopedValue::whole(value, &self.scope);
        self.are_in_type(&value.ty()) || self.are_captured_in(&value)
    }

    fn are_in_local(&self, binding: BindingId, scope: &Rc<CallScope<'p>>) -> bool {
        scope.type_of(binding).is_some_and(|ty| {
            self.are_in_type(&ty)
                || ty.holds_function()
                    && (scope.value_of(binding)).is_some_and(|value| self.are_captured_in(&value))
        })
    }

    fn are_captured_in(&self, value: &ScopedValue<'p>) -> bool {
        (self.closures.by(value).iter()).any(|closure| self.are_moved_into(closure))
    }

    fn are_moved_into(&self, closure: &ScopedClosure<'p>) -> bool {
        let captures = closure.lambda.facts.moved_capture_bindings();
        (captures.into_iter()).any(|captured| self.are_in_local(captured, &closure.scope))
    }

    fn are_in_type(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(..) => false,
            _ if ty.holds_function() => ty.parts().into_iter().any(|part| self.are_in_type(part)),
            _ => (self.moving.iter())
                .any(|owner| ty.holds_outside_references(&Type::Generic(*owner))),
        }
    }
}
