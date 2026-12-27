use super::callee_slots::CalleeSlots;
use super::part_slots::PartSlots;
use super::slot_search::SlotSearch;
use crate::emit::function_slots::function_slot::FunctionSlot;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::emit::function_slots::slot_signature::SlotSignature;
use crate::types::{PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind};

pub(super) struct CallSlots<'s, 'a, S> {
    search: &'s mut S,
    callees: CalleeSlots<'a>,
}

impl<'s, 'a, S: SlotSearch<'a>> CallSlots<'s, 'a, S> {
    pub(super) fn new(search: &'s mut S) -> Self {
        let callees = search.callees();
        Self { search, callees }
    }

    pub(super) fn call(&mut self, call: &PassedCall, expr: &TypedExpr, reach: TypeReach) -> Type {
        let signature = self.called_signature(call.callee);
        match (
            &signature.parameters[..],
            self.lets_rustc_find_the_type(call),
        ) {
            ([element @ Type::Var(_), ..], true) => self.listed(element, call.arguments, reach),
            _ => self.passed(&signature, call, reach),
        }
        self.search.shapes().value(signature.result, expr)
    }

    fn lets_rustc_find_the_type(&self, call: &PassedCall) -> bool {
        self.callees.lists_its_arguments(call.callee)
            && (call.arguments.iter().skip(1)).all(|argument| Self::ignores_hint(&argument.value))
    }

    fn ignores_hint(element: &TypedExpr) -> bool {
        matches!(element.kind, TypedExprKind::Leaf(_) | TypedExprKind::Fn(_))
    }

    fn called_signature(&mut self, callee: &TypedExpr) -> SlotSignature {
        let shape = self.search.expr(callee, TypeReach::Open);
        if let Type::Var(called) = shape {
            self.search.calls().mark(called);
        }
        (self.search.shapes().signature_of(&shape, &callee.ty))
            .expect("a typed callee has a function type")
    }

    fn listed(&mut self, element: &Type, arguments: &[TypedArgument], reach: TypeReach) {
        let values = (arguments.iter())
            .map(|argument| self.search.expr(&argument.value, reach))
            .collect();
        let mut flows = self.search.flows();
        if let Some(listed) = flows.merged(FunctionSlot::of_elements(), values, reach) {
            flows.flow(&listed, element, reach);
        }
    }

    fn passed(&mut self, signature: &SlotSignature, call: &PassedCall, reach: TypeReach) {
        let is_list = self.callees.lists_its_arguments(call.callee);
        let parameters = signature.parameters.iter().zip(call.arguments);
        for (position, (parameter, argument)) in parameters.enumerate() {
            let is_returned = (self.search.flows()).shares_slot(parameter, &signature.result);
            let reach = match reach {
                _ if self.callees.hides_type(call.callee, position) => TypeReach::Open,
                _ if is_returned => reach,
                _ => TypeReach::Open,
            };
            let mut parts = if is_list {
                PartSlots::new(self.search)
            } else {
                PartSlots::of_arguments(self.search, &signature.result)
            };
            parts.one(&argument.value, parameter, reach);
        }
    }
}
