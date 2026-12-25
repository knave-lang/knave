use super::call_arguments::{CallArguments, StoredValue};
use super::double_borrows::DoubleBorrows;
use super::held_lends::HeldLends;
use super::holding_locals::HoldingLocal;
use super::kept_functions::KeptFunctions;
use super::lend_flows::LendFlows;
use super::lent_arguments::LentArguments;
use super::settled_types::SettledTypes;
use crate::ownership::result_ties::ResultTies;
use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedLambda};

pub(super) struct StrandedValues<'c, 'p> {
    pub(super) lent: &'c LentArguments<'c, 'p>,
    pub(super) flows: &'c LendFlows<'c, 'p>,
    pub(super) ties: &'c ResultTies<'p>,
    pub(super) functions: &'c KeptFunctions<'p>,
    pub(super) settled: &'c SettledTypes<'p>,
}

impl<'p> StrandedValues<'_, 'p> {
    pub(super) fn within(&self, lambda: &'p TypedLambda) -> HeldLends<'p> {
        (lambda.body.expressions())
            .map(|expr| self.anywhere_in(expr))
            .fold(self.in_locals(), HeldLends::merged)
    }

    fn in_locals(&self) -> HeldLends<'p> {
        (self.flows.locals())
            .filter(|local| local.held.reach_a_closure() && self.has_no_type_for(local))
            .map(|local| local.held.clone())
            .fold(HeldLends::default(), HeldLends::merged)
    }

    fn has_no_type_for(&self, local: &HoldingLocal<'p>) -> bool {
        let ty = &local.binder.ty;
        local.is_assigned_each_turn
            || local.binder.annotated
            || self.functions.are_written_in_an_annotation_of(ty)
    }

    fn anywhere_in(&self, expr: &'p TypedExpr) -> HeldLends<'p> {
        (expr.children().into_iter())
            .map(|child| self.anywhere_in(child))
            .fold(self.at(expr), HeldLends::merged)
    }

    fn at(&self, expr: &'p TypedExpr) -> HeldLends<'p> {
        let held = self.flows.held_by(expr);
        let has_no_type = self.joins_closures(expr, &held)
            && KeptFunctions::have_no_room_for(held.closures.len(), &expr.ty);
        let in_call = PassedCall::of(expr)
            .map(|call| self.in_call(expr, &call))
            .unwrap_or_default();
        if has_no_type || Self::outlives_a_local(expr, &held) {
            held.merged(in_call)
        } else {
            in_call
        }
    }

    fn in_call(&self, expr: &'p TypedExpr, call: &PassedCall<'p>) -> HeldLends<'p> {
        let stored = CallArguments::new(self.ties, call).stored();
        let held = self
            .passed_by(call)
            .merged(self.stored_twice_borrowed(&stored))
            .merged(self.lent_functions(call));
        match &expr.kind {
            TypedExprKind::Assign(_) => held,
            _ => held.merged(self.emptied_into_another(&stored)),
        }
    }

    fn lent_functions(&self, call: &PassedCall<'p>) -> HeldLends<'p> {
        let lent = self.lent.of(call);
        if (lent.arguments.iter()).any(|argument| KeptFunctions::are_borrowed_by(&argument.ty)) {
            lent
        } else {
            HeldLends::default()
        }
    }

    fn joins_closures(&self, expr: &'p TypedExpr, held: &HeldLends<'p>) -> bool {
        (expr.children().into_iter())
            .all(|child| self.flows.held_by(child).closures.len() < held.closures.len())
    }

    fn outlives_a_local(expr: &TypedExpr, held: &HeldLends<'p>) -> bool {
        let locals = expr.binders();
        matches!(&expr.kind, TypedExprKind::Control(TypedControl::Block(_)))
            && (held.hidden_owners().iter())
                .filter_map(|owner| owner.field_place())
                .any(|place| locals.iter().any(|local| local.binding == place.root))
    }

    fn passed_by(&self, call: &PassedCall<'p>) -> HeldLends<'p> {
        if !self.takes_functions_in_data(call) {
            return HeldLends::default();
        }
        (call.arguments.iter())
            .map(|argument| self.flows.held_by(&argument.value))
            .filter(HeldLends::reach_a_closure)
            .fold(HeldLends::default(), HeldLends::merged)
    }

    fn takes_functions_in_data(&self, call: &PassedCall<'p>) -> bool {
        (self.lent.called_definition(call.callee)).is_some_and(|definition| {
            (self.settled.parameters(definition).iter()).any(KeptFunctions::are_in_data)
        })
    }

    fn stored_twice_borrowed(&self, stored: &[StoredValue<'p>]) -> HeldLends<'p> {
        (stored.iter())
            .filter(|stored| DoubleBorrows::are_in(&stored.value.ty))
            .map(|stored| (self.flows.held_by(stored.value), stored.is_an_item))
            .filter(|(held, is_an_item)| *is_an_item || Self::hides_a_temporary(held))
            .map(|(held, _)| held)
            .fold(HeldLends::default(), HeldLends::merged)
    }

    fn hides_a_temporary(held: &HeldLends<'p>) -> bool {
        (held.hidden_owners().iter()).any(|owner| owner.field_place().is_none())
    }

    fn emptied_into_another(&self, stored: &[StoredValue<'p>]) -> HeldLends<'p> {
        (stored.iter())
            .filter(|stored| !stored.is_an_item && stored.is_built_here())
            .map(|stored| self.flows.held_by(stored.value))
            .filter(HeldLends::reach_a_closure)
            .fold(HeldLends::default(), HeldLends::merged)
    }
}
