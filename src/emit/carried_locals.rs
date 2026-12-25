use rustc_hash::FxHashMap;

use super::borrow_flows::{BorrowFlows, BoundValue};
use super::call_stores::CallStores;
use super::carried_step::CarriedStep;
use super::kept_stores::KeptStores;
use super::owner_rules::OwnerRules;
use super::pattern_reach::PatternReach;
use super::store_target::StoreTarget;
use crate::core::BindingId;
use crate::ownership::CarriedType;
use crate::types::owners::MentionedLocals;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub struct CarriedLocals<'b, 'p> {
    rules: &'b OwnerRules<'p>,
    form: &'b TypedExpr,
    flows: &'b BorrowFlows<'b>,
    held: HeldCarriage,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct HeldCarriage {
    by_local: FxHashMap<BindingId, CarriedType>,
    stores: KeptStores,
}

impl HeldCarriage {
    fn add(&mut self, local: BindingId, carried: CarriedType) {
        let known = self.by_local.remove(&local).unwrap_or(CarriedType::Free);
        self.by_local.insert(local, known.merged(carried));
    }
}

impl<'b, 'p> CarriedLocals<'b, 'p> {
    pub fn from(
        (rules, form): (&'b OwnerRules<'p>, &'b TypedExpr),
        flows: &'b BorrowFlows<'b>,
        starts: Vec<(BindingId, CarriedType)>,
    ) -> Self {
        let mut held = HeldCarriage::default();
        for (local, carried) in starts {
            held.add(local, carried);
        }
        let mut locals = Self {
            rules,
            form,
            flows,
            held,
        };
        locals.settle();
        locals
    }

    fn settle(&mut self) {
        loop {
            let before = self.held.clone();
            self.follow_bindings();
            self.follow_stores();
            if self.held == before {
                return;
            }
        }
    }

    pub fn into_stores(self) -> KeptStores {
        self.held.stores
    }

    pub fn of(&self, expr: &TypedExpr) -> CarriedType {
        if !self.rules.held_borrows().may_hold(&expr.ty) {
            return CarriedType::Free;
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.of_local(*local),
            TypedExprKind::Leaf(_) | TypedExprKind::Recur(_) => CarriedType::Free,
            TypedExprKind::Fn(_) => self.captured_by(expr),
            TypedExprKind::Control(control) => {
                self.merged_into(expr, control.results().into_iter())
            }
            TypedExprKind::Call(callee, _)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                self.merged_into(expr, lambda.body.tail().into_iter())
            }
            _ => self.merged_into(expr, expr.children().into_iter()),
        }
    }

    fn of_local(&self, local: BindingId) -> CarriedType {
        let carried = self.held.by_local.get(&local);
        carried.cloned().unwrap_or(CarriedType::Free)
    }

    fn captured_by(&self, closure: &TypedExpr) -> CarriedType {
        let mut captured = MentionedLocals::of(closure).into_iter();
        if captured.any(|(local, _)| !self.of_local(local).is_free()) {
            CarriedType::Whole
        } else {
            CarriedType::Free
        }
    }

    fn merged_into<'e>(
        &self,
        parent: &TypedExpr,
        parts: impl Iterator<Item = &'e TypedExpr>,
    ) -> CarriedType {
        parts
            .map(|part| (part, self.of(part)))
            .filter(|(_, carried)| !carried.is_free())
            .map(|(part, carried)| CarriedStep::new(self.rules).into_parent(parent, part, carried))
            .fold(CarriedType::Free, CarriedType::merged)
    }

    fn follow_bindings(&mut self) {
        let flows = self.flows;
        for binding in &flows.bindings {
            match binding {
                BoundValue::Name(binder, value) => self.held.add(binder.binding, self.of(value)),
                BoundValue::Pattern(pattern, value) => {
                    let names = PatternReach::new(self.rules.program());
                    for (binder, carried) in names.binders(pattern, self.of(value)) {
                        self.held.add(binder.binding, carried);
                    }
                }
            }
        }
    }

    fn follow_stores(&mut self) {
        let flows = self.flows;
        for expr in &flows.calls {
            let Some(call) = PassedCall::of(expr) else {
                continue;
            };
            for (position, argument) in call.arguments.iter().enumerate() {
                let carried = self.of(&argument.value);
                if !carried.is_free() {
                    (CallStores::new(self.rules)
                        .targets_of(call, position, carried)
                        .iter())
                    .for_each(|target| self.store(*target));
                }
            }
        }
    }

    fn store(&mut self, target: StoreTarget<'_>) {
        if let StoreTarget::Local(local, _) = target {
            self.held.add(local, CarriedType::Whole);
            if self.flows.locals.contains(&local) {
                return;
            }
        }
        if target.is_kept_after(self.rules, self.form) {
            self.held.stores.add(target);
        }
    }
}
