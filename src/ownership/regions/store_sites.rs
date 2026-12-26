use super::region_rules::RegionRules;
use super::stored_arguments::{Store, StoredArguments};
use crate::types::{
    PassedCall, TypedArgument, TypedAssignment, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct StoreSite<'e> {
    pub target: &'e TypedExpr,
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
        if let TypedExprKind::Assign(assignment) = &expr.kind {
            self.assignment(assignment);
        }
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) {
            self.call(callee, arguments);
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn assignment(&mut self, assignment: &'e TypedAssignment) {
        self.site(&assignment.place().value, &assignment.value().value);
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &'e [TypedArgument]) {
        for store in self.stores_of(callee) {
            if let (Some(target), Some(value)) =
                (arguments.get(store.target), arguments.get(store.value))
            {
                self.site(&target.value, &value.value);
            }
        }
    }

    fn stores_of(&self, callee: &TypedExpr) -> Vec<Store> {
        let mut stores = StoredArguments::of(&callee.ty).stores(self.rules.program());
        if let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = callee.kind {
            stores.extend(self.rules.stores_of(binding).positions.iter().cloned());
        }
        stores
    }

    fn site(&mut self, target: &'e TypedExpr, value: &'e TypedExpr) {
        if self.rules.carries_borrow(&value.ty) {
            self.sites.push(StoreSite { target, value });
        }
    }
}
