use super::looked_up_key::LookedUpKey;
use super::region_rules::RegionRules;
use super::store::{Store, StoredPart};
use super::store_target::StoreTarget;
use super::stored_arguments::StoredArguments;
use crate::core::BindingId;
use crate::types::{
    AccessStep, Type, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf,
};

pub(super) struct StoreSite<'e> {
    pub target: StoreTarget<'e>,
    pub value: &'e TypedExpr,
    pub looked_up_through: Option<BindingId>,
}

pub(super) struct StoreSites<'r, 'e> {
    rules: &'r dyn RegionRules,
    sites: Vec<StoreSite<'e>>,
}

impl<'r, 'e> StoreSites<'r, 'e> {
    pub(super) fn of(rules: &'r dyn RegionRules, lambda: &'e TypedLambda) -> Vec<StoreSite<'e>> {
        let mut found = Self {
            rules,
            sites: Vec::new(),
        };
        for expr in lambda.body.expressions() {
            found.expr(expr);
        }
        found.sites
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Assign(assignment) => self.assignment(assignment),
            TypedExprKind::Call(callee, arguments) => self.call(callee, arguments),
            _ => {}
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn assignment(&mut self, assignment: &'e TypedAssignment) {
        let target = StoreTarget::assigned(assignment);
        self.stored_whole(target.clone(), &assignment.value().value);
        for step in assignment.keyed_path().steps() {
            if let AccessStep::MapKey(key) = step {
                self.looked_up(target.clone(), &key.value);
            }
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &'e [TypedArgument]) {
        for store in self.stores_of(callee) {
            if let (Some(target), Some(value)) =
                (arguments.get(store.target), arguments.get(store.value))
            {
                let target = self.target_of(callee, &store, &target.value);
                match store.part {
                    StoredPart::Whole => self.stored_whole(target, &value.value),
                    StoredPart::BeneathItsReference => self.looked_up(target, &value.value),
                }
            }
        }
        for changed in self.changed_by(callee) {
            self.joined_lifetimes(&changed, &arguments[changed.target].value);
        }
    }

    fn target_of(
        &self,
        callee: &TypedExpr,
        store: &Store,
        changed: &'e TypedExpr,
    ) -> StoreTarget<'e> {
        let target = StoreTarget::passed(changed, store);
        if self.stores_one_type_parameter(callee, store) {
            target.replaced_whole()
        } else {
            target
        }
    }

    fn stores_one_type_parameter(&self, callee: &TypedExpr, store: &Store) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = callee.kind else {
            return false;
        };
        (self.rules.definition(binding))
            .and_then(|definition| definition.value.ty.parameters())
            .is_some_and(|parameters| {
                let changed = parameters[store.target].referent();
                matches!(changed, Type::Generic(_)) && *changed == parameters[store.value]
            })
    }

    fn changed_by(&self, callee: &TypedExpr) -> Vec<Store> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.rules.stores_of(binding).changed.clone()
            }
            _ => Vec::new(),
        }
    }

    fn joined_lifetimes(&mut self, store: &Store, changed: &'e TypedExpr) {
        if self.rules.program().borrow_lifetimes(changed.ty.referent()) > 1 {
            self.sites.push(StoreSite {
                target: StoreTarget::passed(changed, store),
                value: changed,
                looked_up_through: None,
            });
        }
    }

    fn stores_of(&self, callee: &TypedExpr) -> Vec<Store> {
        let mut stores = self.stores_in_the_body_of(callee);
        Store::complete(
            &mut stores,
            StoredArguments::of_callee(&callee.ty).in_borrowing_places(self.rules.program()),
        );
        stores
    }

    fn stores_in_the_body_of(&self, callee: &TypedExpr) -> Vec<Store> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.rules.stores_of(binding).positions.clone()
            }
            _ => Vec::new(),
        }
    }

    fn stored_whole(&mut self, target: StoreTarget<'e>, value: &'e TypedExpr) {
        if self.rules.carries_borrow(&value.ty) {
            self.sites.push(StoreSite {
                target,
                value,
                looked_up_through: None,
            });
        }
    }

    fn looked_up(&mut self, target: StoreTarget<'e>, value: &'e TypedExpr) {
        let key = LookedUpKey::new(value);
        if key.holds_a_borrow_beneath_its_reference(self.rules) {
            self.sites.push(StoreSite {
                target,
                value,
                looked_up_through: key.reference_read_through(),
            });
        }
    }
}
