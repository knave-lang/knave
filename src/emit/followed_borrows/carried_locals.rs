use super::borrow_flows::{BorrowFlows, BoundValue};
use super::carried_step::{CarriedStep, PlaceUse};
use super::followed_call::FollowedCall;
use super::function_flows::FunctionFlows;
use super::passed_borrow::PassedBorrow;
use super::pattern_reach::PatternReach;
use crate::emit::held_locals::{HeldLocals, HeldValue};
use crate::emit::store_target::StoreTarget;
use crate::emit::store_targets::StoreTargets;
use crate::ownership::CarriedType;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub struct CarriedLocals<'b, 'e, 'p> {
    functions: FunctionFlows<'b, 'p>,
    flows: &'b BorrowFlows<'e>,
    held: HeldLocals,
    stores: StoreTargets,
}

impl<'b, 'e, 'p> CarriedLocals<'b, 'e, 'p> {
    pub fn from(
        functions: FunctionFlows<'b, 'p>,
        flows: &'b BorrowFlows<'e>,
        starts: HeldLocals,
    ) -> Self {
        let mut locals = Self {
            functions,
            flows,
            held: starts,
            stores: StoreTargets::default(),
        };
        locals.settle();
        locals
    }

    fn settle(&mut self) {
        loop {
            let before = (self.held.clone(), self.stores.clone());
            self.follow_bindings();
            self.follow_stores();
            if self.held == before.0 && self.stores == before.1 {
                return;
            }
        }
    }

    pub fn stores(&self) -> &StoreTargets {
        &self.stores
    }

    pub fn into_held(self) -> HeldLocals {
        self.held
    }

    pub fn returned_by(&self, lambda: &TypedLambda) -> CarriedType {
        let tail = (lambda.body.tail()).map_or(CarriedType::Free, |tail| self.of(tail));
        (self.flows.early_returns.iter())
            .map(|tried| self.error_of(tried))
            .fold(tail, CarriedType::merged)
    }

    fn error_of(&self, tried: &TypedExpr) -> CarriedType {
        let enums = self
            .functions
            .rules()
            .program()
            .declarations
            .types()
            .enums();
        let may_carry = (enums.result_error(&tried.ty))
            .is_some_and(|error| self.functions.rules().held_borrows().may_hold(error));
        if may_carry && !self.of(tried).is_free() {
            CarriedType::Whole
        } else {
            CarriedType::Free
        }
    }

    pub fn written_to(&self, parameters: &[TypedBinder]) -> Vec<CarriedType> {
        let held = self.functions.rules().held_borrows();
        (parameters.iter())
            .map(|parameter| match &parameter.ty {
                ty if held.may_write_through(ty) => self.held.of(parameter.binding),
                _ => CarriedType::Free,
            })
            .collect()
    }

    pub fn of(&self, expr: &TypedExpr) -> CarriedType {
        self.of_a_place(expr, PlaceUse::Read)
    }

    fn of_a_place(&self, expr: &TypedExpr, place_use: PlaceUse) -> CarriedType {
        let held = self.functions.rules().held_borrows();
        if !place_use.lends(expr) && !held.may_hold(&expr.ty) {
            return CarriedType::Free;
        }
        self.of_the_form(expr, place_use)
    }

    fn of_the_form(&self, expr: &TypedExpr, place_use: PlaceUse) -> CarriedType {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.held.read_at(*local, expr),
            TypedExprKind::Leaf(_) | TypedExprKind::Recur(_) => CarriedType::Free,
            TypedExprKind::Fn(_) => self.captured_by(expr),
            TypedExprKind::Control(control) => {
                self.merged_into(expr, place_use, control.results().into_iter())
            }
            TypedExprKind::Call(callee, _)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                self.merged_into(expr, place_use, lambda.body.tail().into_iter())
            }
            _ => self.merged_into(expr, place_use, expr.children().into_iter()),
        }
    }

    fn captured_by(&self, closure: &TypedExpr) -> CarriedType {
        if self.held.are_mentioned_in(closure) {
            CarriedType::Whole
        } else {
            CarriedType::Free
        }
    }

    fn merged_into<'c>(
        &self,
        parent: &TypedExpr,
        place_use: PlaceUse,
        parts: impl Iterator<Item = &'c TypedExpr>,
    ) -> CarriedType {
        parts
            .map(|part| (part, self.of_a_place(part, PlaceUse::of_a_part(parent))))
            .filter(|(part, carried)| !carried.is_free() || self.held.lend(part))
            .map(|(part, carried)| {
                CarriedStep::new(self.known(), place_use).into_parent(parent, part, carried)
            })
            .fold(CarriedType::Free, CarriedType::merged)
    }

    fn known(&self) -> FunctionFlows<'_, 'p> {
        self.functions.beside(&self.held)
    }

    fn follow_bindings(&mut self) {
        let flows = self.flows;
        for binding in &flows.bindings {
            match binding {
                BoundValue::Name(binder, value) => self.bind(binder, self.of(value)),
                BoundValue::Argument(binder, argument) => {
                    self.bind(binder, self.passed(argument));
                }
                BoundValue::Pattern(pattern, value) => {
                    let names = PatternReach::new(self.functions.rules().program());
                    for (binder, carried) in names.binders(pattern, self.of(value)) {
                        self.bind(binder, carried);
                    }
                }
            }
        }
    }

    fn bind(&mut self, binder: &TypedBinder, carried: CarriedType) {
        if !carried.is_free() {
            let value = HeldValue::everywhere(carried);
            self.held.extend([(binder.binding, value)]);
        }
    }

    fn passed(&self, argument: &TypedArgument) -> CarriedType {
        let carried = self.of(&argument.value);
        if carried.is_free() && !self.held.lend(&argument.value) {
            carried
        } else {
            PassedBorrow::of(self.functions.rules(), argument).around(carried)
        }
    }

    fn follow_stores(&mut self) {
        let flows = self.flows;
        for expr in &flows.calls {
            let Some(call) = PassedCall::of(expr) else {
                continue;
            };
            if !self.of(call.callee).is_free() {
                let stores = FollowedCall::new(self.known(), call).stores_of_callee();
                self.store_each(&stores);
            }
            for (position, argument) in call.arguments.iter().enumerate() {
                let carried = self.of(&argument.value);
                if !carried.is_free() || self.held.lend(&argument.value) {
                    let known = FollowedCall::new(self.known(), call);
                    let stores = known.stores_of(position, carried);
                    self.store_each(&stores);
                }
            }
        }
    }

    fn store_each(&mut self, stores: &StoreTargets) {
        (stores.iter()).for_each(|target| self.store(target));
    }

    fn store(&mut self, target: StoreTarget<'_>) {
        let is_kept_inside = match target {
            StoreTarget::Local(local, _) => {
                self.held.extend([(local, HeldValue::anywhere())]);
                false
            }
            StoreTarget::Through(reference) => {
                self.held.extend([(reference, HeldValue::anywhere())]);
                self.flows.parameters.contains(&reference)
            }
            StoreTarget::Elsewhere => false,
        };
        if !is_kept_inside {
            self.stores.add(target);
        }
    }
}
