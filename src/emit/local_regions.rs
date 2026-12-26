use super::borrow_flows::{BorrowFlows, BoundValue};
use super::carried_locals::CarriedLocals;
use super::closure_search::ClosureSearch;
use super::held_locals::{HeldLocals, HeldReads, HeldValue};
use super::kept_stores::KeptStores;
use super::local_reads::HeldFrom;
use super::owner_rules::OwnerRules;
use super::store_target::StoreTarget;
use super::store_targets::StoreTargets;
use crate::core::BindingId;
use crate::ownership::CarriedType;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct LocalRegions<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> LocalRegions<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn first_value(self, local: BindingId, carried: CarriedType) -> HeldValue {
        HeldValue {
            carried,
            reads: self.reads_of_the_first_value(local),
        }
    }

    pub fn need_the_first_value(self, local: BindingId) -> bool {
        self.rules.locals().reads().exist_for(local)
            && !self.reads_of_the_first_value(local).are_none()
    }

    pub fn kept_after(self, stores: &StoreTargets, code: &TypedExpr) -> KeptStores {
        let mut kept = KeptStores::default();
        (stores.iter())
            .filter(|target| self.keep_after(*target, code))
            .for_each(|target| kept.add(target));
        kept
    }

    fn keep_after(self, target: StoreTarget<'_>, code: &TypedExpr) -> bool {
        match target {
            StoreTarget::Local(local, ty) => {
                self.need_a_value_stored_by(local, code)
                    || self.rules.held_borrows().drop_may_read(ty)
            }
            StoreTarget::Through(_) | StoreTarget::Elsewhere => true,
        }
    }

    fn need_a_value_stored_by(self, local: BindingId, code: &TypedExpr) -> bool {
        self.rules.locals().is_used_after(local, code) && !self.reads_after(local, code).are_none()
    }

    fn reads_of_the_first_value(self, local: BindingId) -> HeldReads {
        let reads = (self.rules.locals().reads()).held_from(local, HeldFrom::Binding);
        let is_replaced = reads != HeldReads::Everywhere;
        if is_replaced && self.reaches_a_live_place(local, self.first_value_code(local)) {
            HeldReads::Everywhere
        } else {
            reads
        }
    }

    fn reads_after(self, local: BindingId, code: &TypedExpr) -> HeldReads {
        let reads = (self.rules.locals().reads()).held_from(local, HeldFrom::After(code));
        let is_replaced = reads != HeldReads::Everywhere;
        if is_replaced && self.reaches_a_live_place(local, Some(code)) {
            HeldReads::Everywhere
        } else {
            reads
        }
    }

    fn first_value_code(self, local: BindingId) -> Option<&'p TypedExpr> {
        let flows = BorrowFlows::within_definition(self.rules.locals().definition());
        (flows.bindings.into_iter()).find_map(|bound| match bound {
            BoundValue::Name(binder, value) => (binder.binding == local).then_some(value),
            BoundValue::Argument(binder, argument) => {
                (binder.binding == local).then_some(&argument.value)
            }
            BoundValue::Pattern(pattern, value) => {
                let mut names = pattern.binders().into_iter();
                names.any(|name| name.binding == local).then_some(value)
            }
        })
    }

    fn reaches_a_live_place(self, local: BindingId, code: Option<&TypedExpr>) -> bool {
        let closures = ClosureSearch::new(self.rules);
        let flows = BorrowFlows::within_definition(self.rules.locals().definition());
        let start = HeldLocals::from_iter([(local, HeldValue::anywhere())]);
        let reached = CarriedLocals::from(closures.functions(), &flows, start);
        (reached.stores().iter()).any(|target| match target {
            StoreTarget::Local(place, _) => code.is_none_or(|code| self.is_live_after(place, code)),
            StoreTarget::Through(_) | StoreTarget::Elsewhere => true,
        })
    }

    fn is_live_after(self, place: BindingId, code: &TypedExpr) -> bool {
        let reads = self.rules.locals().reads();
        !(reads.found_from(place, HeldFrom::After(code))).are_none()
    }
}
