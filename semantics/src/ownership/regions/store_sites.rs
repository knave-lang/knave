use super::crossed_references::CrossedReferences;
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
        self.stored_whole(target, &assignment.value().value);
        for step in assignment.keyed_path().steps() {
            if let AccessStep::MapKey(key) = step {
                self.looked_up(target, &key.value);
            }
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &'e [TypedArgument]) {
        for store in self.stores_of(callee) {
            if let (Some(target), Some(value)) =
                (arguments.get(store.target), arguments.get(store.value))
            {
                let target = StoreTarget::passed(&target.value, &store);
                match store.part {
                    StoredPart::Whole => self.stored_whole(target, &value.value),
                    StoredPart::BeneathItsReference => self.looked_up(target, &value.value),
                }
            }
        }
    }

    fn stores_of(&self, callee: &TypedExpr) -> Vec<Store> {
        let mut stores = self.stores_in_the_body_of(callee);
        let by_type = StoredArguments::of(&callee.ty).stores(self.rules.program());
        for store in (by_type.into_iter()).chain(self.stores_of_the_generics_of(callee)) {
            if !stores
                .iter()
                .any(|known| known.joins_the_arguments_of(&store))
            {
                stores.push(store);
            }
        }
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

    fn stores_of_the_generics_of(&self, callee: &TypedExpr) -> Vec<Store> {
        let (TypedExprKind::Leaf(TypedLeaf::Global(binding, _)), Type::Function(_, instances, _)) =
            (&callee.kind, &callee.ty)
        else {
            return Vec::new();
        };
        (self.rules.stores_of(*binding).generic.iter())
            .map(|store| Self::at_instance(store, &instances[store.target]))
            .collect()
    }

    fn at_instance(store: &Store, target: &Type) -> Store {
        let referent = match target {
            Type::Mut(_, referent) => referent,
            referent => referent,
        };
        Store {
            leading_references: store.leading_references + CrossedReferences::leading(referent),
            ..store.clone()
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
