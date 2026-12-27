use super::callee_slots::CalleeSlots;
use super::part_slots::PartSlots;
use super::slot_search::SlotSearch;
use crate::emit::function_slots::slot_entry::TypeReach;
use crate::emit::function_slots::slot_place::SlotPlace;
use crate::emit::function_slots::slot_signature::SlotSignature;
use crate::types::{PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, ViewCoercion};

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
        let signature = self.called_signature(call, &expr.ty);
        match (signature.parameters(), self.lets_rustc_find_the_type(call)) {
            ([element @ Type::Var(_), ..], true) => self.listed(element, call.arguments, reach),
            _ => self.passed(&signature, call, reach),
        }
        self.search.shapes().value(signature.result().clone(), expr)
    }

    fn lets_rustc_find_the_type(&self, call: &PassedCall) -> bool {
        self.callees.lists_its_arguments(call.callee)
            && (call.arguments.iter().skip(1)).all(|argument| Self::ignores_hint(&argument.value))
    }

    fn ignores_hint(element: &TypedExpr) -> bool {
        matches!(element.kind, TypedExprKind::Leaf(_) | TypedExprKind::Fn(_))
    }

    fn called_signature(&mut self, call: &PassedCall, result: &Type) -> SlotSignature {
        let shape = self.search.expr(call.callee, TypeReach::Open);
        if let Type::Var(called) = shape {
            self.search.calls().mark(called);
        }
        self.search.shapes().signature_of(&shape, call, result)
    }

    fn listed(&mut self, element: &Type, arguments: &[TypedArgument], reach: TypeReach) {
        let values = (arguments.iter())
            .map(|argument| self.search.expr(&argument.value, reach))
            .collect();
        let mut flows = self.search.flows();
        if let Some(listed) = flows.merged(SlotPlace::List, values, reach) {
            flows.flow(&listed, element, reach);
        }
    }

    fn passed(&mut self, signature: &SlotSignature, call: &PassedCall, reach: TypeReach) {
        let rust_types = self.callees.program().declarations.types().rust_types();
        for (position, (parameter, argument)) in
            (signature.parameters().iter().zip(call.arguments)).enumerate()
        {
            let coercion = ViewCoercion::new(parameter.referent(), &argument.value.ty);
            if coercion.views_vector(rust_types) {
                self.borrowed_as_slice(&argument.value, parameter);
            } else {
                let is_returned = (self.search.flows()).shares_slot(parameter, signature.result());
                let reach = match reach {
                    _ if self.callees.hides_type(call.callee, position) => TypeReach::Open,
                    _ if is_returned => reach,
                    _ => TypeReach::Open,
                };
                self.parts(call, signature)
                    .one(&argument.value, parameter, reach);
            }
        }
    }

    fn parts<'p>(
        &'p mut self,
        call: &PassedCall,
        signature: &'p SlotSignature,
    ) -> PartSlots<'p, S> {
        if self.callees.lists_its_arguments(call.callee) {
            PartSlots::new(self.search)
        } else {
            PartSlots::of_arguments(self.search, signature.result())
        }
    }

    fn borrowed_as_slice(&mut self, vector: &TypedExpr, parameter: &Type) {
        let shape = self.search.expr(vector, TypeReach::Open);
        (self.search.flows()).flow(&shape, parameter, TypeReach::Open);
    }
}
