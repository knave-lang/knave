use rustc_hash::FxHashSet;

use super::error_explanation::ErrorExplanation;
use super::open_reports::OpenReports;
use super::ty::TypeVar;
use super::type_variables::TypeVariables;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::source::Span;

struct MissingAnnotation {
    definition: BindingId,
    open_vars: Vec<TypeVar>,
    diagnostic: Diagnostic,
}

#[derive(Default)]
pub struct MissingAnnotations {
    reports: Vec<MissingAnnotation>,
    open_after_finalizer: FxHashSet<TypeVar>,
}

impl MissingAnnotations {
    pub fn defer(
        &mut self,
        definition: BindingId,
        open_vars: Vec<TypeVar>,
        diagnostic: Diagnostic,
    ) {
        self.reports.push(MissingAnnotation {
            definition,
            open_vars,
            diagnostic,
        });
    }

    pub fn note_open_after_finalizer(&mut self, variables: TypeVariables) {
        let vars = self.reports.iter().flat_map(|report| &report.open_vars);
        let open = vars.filter(|var| Self::is_open(**var, variables));
        self.open_after_finalizer = open.copied().collect();
    }

    pub fn retire_fixed_later(&mut self, variables: TypeVariables) -> bool {
        let open_after_finalizer = std::mem::take(&mut self.open_after_finalizer);
        let fixed_later =
            |var: &TypeVar| open_after_finalizer.contains(var) && !Self::is_open(*var, variables);
        let reported = self.reports.len();
        self.reports
            .retain(|report| !report.open_vars.iter().all(fixed_later));
        self.reports.len() < reported
    }

    pub fn retire_explained(&mut self, explanation: &ErrorExplanation) {
        self.reports
            .retain(|report| !explanation.explains(report.definition, &report.open_vars));
    }

    pub fn is_empty(&self) -> bool {
        self.reports.is_empty()
    }

    fn is_open(var: TypeVar, variables: TypeVariables) -> bool {
        !variables.open_roots(var).is_empty()
    }

    pub fn roots(&self, roots_of: impl Fn(TypeVar) -> Vec<TypeVar>) -> FxHashSet<TypeVar> {
        let vars = self.reports.iter().flat_map(|report| &report.open_vars);
        vars.flat_map(|var| roots_of(*var)).collect()
    }

    pub fn one_per_variable(
        self,
        mut reported_roots: FxHashSet<TypeVar>,
        roots_of: impl Fn(TypeVar) -> Vec<TypeVar>,
        reads_of: impl Fn(&[TypeVar]) -> Vec<Span>,
    ) -> OpenReports {
        let mut reports = OpenReports::default();
        for report in self.reports {
            let roots = report.open_vars.iter().flat_map(|var| roots_of(*var));
            let new_roots: Vec<TypeVar> =
                roots.filter(|root| reported_roots.insert(*root)).collect();
            if !new_roots.is_empty() {
                reports.push(reads_of(&new_roots), report.diagnostic);
            }
        }
        reports
    }
}

#[cfg(test)]
mod tests {
    use super::MissingAnnotations;
    use crate::types::type_variables::TypeVariables;
    use crate::types::unifier::Unifier;

    #[test]
    fn no_report_is_retired_when_none_was_deferred() {
        let unifier = Unifier::default();
        let mut missing = MissingAnnotations::default();
        assert!(!missing.retire_fixed_later(TypeVariables::new(&unifier)));
    }
}
