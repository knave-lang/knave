use crate::core::BindingId;
use crate::source::Span;
use crate::types::GenericAnswer;
use crate::types::checker::TypeChecker;
use crate::types::forms::{
    MissingTraitReports, ProgramRustTypeLookups, TraitSatisfaction, UnificationTrials,
};
use crate::types::obligation_discharge::ObligationDischarge;
use crate::types::ty::{Bound, Type};
use crate::types::unification_trial::UnificationTrial;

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

impl ProgramRustTypeLookups for TypeChecker {
    fn holds_a_rust_type_of_the_program(&self, ty: &Type) -> bool {
        let program_rust_types = &self.collected.checking_facts.program_rust_types;
        program_rust_types.occur_in(ty)
    }
}

impl UnificationTrials for TypeChecker {
    fn could_unify(&self, left: &Type, right: &Type, span: Span) -> bool {
        let projections = self.declarations.traits().table.projections();
        UnificationTrial::new(&self.unifier, projections).accepts(left, right, span)
    }
}

impl MissingTraitReports for TypeChecker {
    fn report_missing_trait(&mut self, bound: &Bound, implementor: &Type, span: Span) {
        ObligationDischarge::new(self).report_missing_trait(bound, implementor, span);
    }
}
