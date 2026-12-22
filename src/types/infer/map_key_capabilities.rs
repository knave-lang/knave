use crate::core::BindingId;
use crate::source::Span;
use crate::types::GenericAnswer;
use crate::types::checker::TypeChecker;
use crate::types::forms::{MissingTraitReports, TraitSatisfaction};
use crate::types::obligation_discharge::ObligationDischarge;
use crate::types::ty::{Bound, Type};

impl TraitSatisfaction for TypeChecker {
    fn trait_at_path(&self, path: &str) -> Option<BindingId> {
        let table = &self.declarations.traits().table;
        table.with_paths(&[path]).first().copied()
    }

    fn satisfies(&self, bound: &Bound, implementor: &Type) -> bool {
        let table = &self.declarations.traits().table;
        table.satisfies(bound, implementor, &GenericAnswer::never())
    }

    fn fitting_arguments(&self, bound: &Bound, implementor: &Type) -> Vec<Type> {
        let rows = self.declarations.traits().table.rows(bound.binding);
        (rows.fitting_rows(bound, implementor).into_iter())
            .map(|row| row.argument)
            .collect()
    }
}

impl MissingTraitReports for TypeChecker {
    fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        ObligationDischarge::new(self).report_missing_trait(bound, implementor, span);
    }
}
