use crate::core::BindingId;
use crate::source::Span;
use crate::types::assumed_collections::CollectionAssumption;
use crate::types::checker::TypeChecker;
use crate::types::forms::{AssumedCollectionRecords, MissingTraitReports, TraitSatisfaction};
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedExpr;

impl TraitSatisfaction for TypeChecker {
    fn trait_at_path(&self, path: &str) -> Option<BindingId> {
        let table = &self.declarations.traits().table;
        table.with_paths(&[path]).first().copied()
    }

    fn satisfies(&self, bound: &Bound, implementor: &Type) -> bool {
        let table = &self.declarations.traits().table;
        table.satisfies(bound, implementor, &|_, _| false)
    }
}

impl MissingTraitReports for TypeChecker {
    fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        TypeChecker::report_missing_trait(self, bound, implementor, span);
    }
}

impl AssumedCollectionRecords for TypeChecker {
    fn record_assumption(&mut self, target: &TypedExpr, assumption: CollectionAssumption) {
        self.assumed_collections.assume(target, assumption);
    }
}
