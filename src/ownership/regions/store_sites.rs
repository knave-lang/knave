use super::region_rules::RegionRules;
use super::store::Store;
use super::store_target::StoreTarget;
use super::stored_arguments::StoredArguments;
use crate::types::{
    TypedArgument, TypedAssignment, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct StoreSite<'e> {
    pub target: StoreTarget<'e>,
    pub value: &'e TypedExpr,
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
        self.site(target, &assignment.value().value);
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &'e [TypedArgument]) {
        for store in self.stores_of(callee) {
            if let (Some(target), Some(value)) =
                (arguments.get(store.target), arguments.get(store.value))
            {
                self.site(StoreTarget::passed(&target.value, &store), &value.value);
            }
        }
    }

    fn stores_of(&self, callee: &TypedExpr) -> Vec<Store> {
        let mut stores = self.stores_in_the_body_of(callee);
        let by_type = StoredArguments::of(&callee.ty).stores(self.rules.program());
        for store in by_type {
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

    fn site(&mut self, target: StoreTarget<'e>, value: &'e TypedExpr) {
        if self.rules.carries_borrow(&value.ty) {
            self.sites.push(StoreSite { target, value });
        }
    }
}
