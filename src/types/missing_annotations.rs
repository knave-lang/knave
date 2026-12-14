use rustc_hash::FxHashSet;

use super::ty::{Type, TypeVar};
use super::type_variables::TypeVariables;
use crate::diagnostic::{Diagnostic, Diagnostics};

struct MissingAnnotation {
    open_vars: Vec<TypeVar>,
    diagnostic: Diagnostic,
}

#[derive(Default)]
pub struct MissingAnnotations {
    reports: Vec<MissingAnnotation>,
    open_after_finalizer: FxHashSet<TypeVar>,
}

impl MissingAnnotations {
    pub fn defer(&mut self, open_vars: Vec<TypeVar>, diagnostic: Diagnostic) {
        self.reports.push(MissingAnnotation {
            open_vars,
            diagnostic,
        });
    }

    pub fn await_later_inference(&mut self, variables: TypeVariables) {
        let vars = self.reports.iter().flat_map(|report| &report.open_vars);
        let open = vars.filter(|var| Self::is_open(**var, variables));
        self.open_after_finalizer = open.copied().collect();
    }

    pub fn holds_fixed_later(&self, variables: TypeVariables) -> bool {
        let mut open_after_finalizer = self.open_after_finalizer.iter();
        open_after_finalizer.any(|var| !Self::is_open(*var, variables))
    }

    pub fn retire_fixed_later(&mut self, variables: TypeVariables) {
        let open_after_finalizer = std::mem::take(&mut self.open_after_finalizer);
        let fixed_later =
            |var: &TypeVar| open_after_finalizer.contains(var) && !Self::is_open(*var, variables);
        self.reports
            .retain(|report| !report.open_vars.iter().all(fixed_later));
    }

    fn is_open(var: TypeVar, variables: TypeVariables) -> bool {
        !variables.free_in(&Type::Var(var)).is_empty()
    }

    pub fn roots(&self, roots_of: impl Fn(TypeVar) -> Vec<TypeVar>) -> FxHashSet<TypeVar> {
        let vars = self.reports.iter().flat_map(|report| &report.open_vars);
        vars.flat_map(|var| roots_of(*var)).collect()
    }

    pub fn one_per_variable(
        self,
        mut reported_roots: FxHashSet<TypeVar>,
        roots_of: impl Fn(TypeVar) -> Vec<TypeVar>,
    ) -> Diagnostics {
        let mut diagnostics = Diagnostics::default();
        for report in self.reports {
            let roots = report.open_vars.iter().flat_map(|var| roots_of(*var));
            let new_roots = roots.filter(|root| reported_roots.insert(*root));
            if new_roots.count() > 0 {
                diagnostics.push(report.diagnostic);
            }
        }
        diagnostics
    }
}
