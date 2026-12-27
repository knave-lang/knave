use rustc_hash::{FxHashMap, FxHashSet};

use super::closures::ClosureForms;
use super::passing::ParameterRole;
use super::passing::Parameterized;
use crate::core::BindingId;

#[derive(Default)]
pub struct Regions {
    parameters: FxHashMap<ParameterRole, FxHashSet<BindingId>>,
    crossed_references: FxHashMap<BindingId, usize>,
    closure_forms: ClosureForms,
    #[cfg(debug_assertions)]
    analysed: FxHashMap<ParameterRole, FxHashSet<BindingId>>,
}

impl Regions {
    pub fn record(
        &mut self,
        role: ParameterRole,
        lambda: &impl Parameterized,
        parameters: FxHashSet<BindingId>,
    ) {
        self.mark_analysed(role, lambda);
        self.parameters.entry(role).or_default().extend(parameters);
    }

    pub fn of(&self, role: ParameterRole, lambda: &impl Parameterized) -> FxHashSet<BindingId> {
        self.assert_analysed(role, lambda);
        let Some(recorded) = self.parameters.get(&role) else {
            return FxHashSet::default();
        };
        lambda
            .parameter_bindings()
            .filter(|binding| recorded.contains(binding))
            .collect()
    }

    pub fn record_closure_forms(&mut self, forms: ClosureForms) {
        self.closure_forms = forms;
    }

    pub fn closure_forms(&self) -> &ClosureForms {
        &self.closure_forms
    }

    pub fn tied(&self, closure: &impl Parameterized) -> FxHashSet<BindingId> {
        closure
            .parameter_bindings()
            .filter(|binding| self.closure_forms.tied.contains(binding))
            .collect()
    }

    pub fn record_crossed_references(&mut self, crossed: FxHashMap<BindingId, usize>) {
        self.crossed_references.extend(crossed);
    }

    pub fn crossed_references(&self, target: BindingId) -> usize {
        self.crossed_references.get(&target).copied().unwrap_or(1)
    }

    #[cfg(debug_assertions)]
    fn mark_analysed(&mut self, role: ParameterRole, lambda: &impl Parameterized) {
        self.analysed
            .entry(role)
            .or_default()
            .extend(lambda.parameter_bindings());
    }

    #[cfg(not(debug_assertions))]
    fn mark_analysed(&mut self, _role: ParameterRole, _lambda: &impl Parameterized) {}

    #[cfg(debug_assertions)]
    fn assert_analysed(&self, role: ParameterRole, lambda: &impl Parameterized) {
        let analysed = self.analysed.get(&role);
        assert!(
            lambda
                .parameter_bindings()
                .all(|parameter| analysed.is_some_and(|analysed| analysed.contains(&parameter))),
            "the emitter reads a region the ownership stage did not record"
        );
    }

    #[cfg(not(debug_assertions))]
    fn assert_analysed(&self, _role: ParameterRole, _lambda: &impl Parameterized) {}
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use rustc_hash::FxHashSet;

    use super::{ParameterRole, Parameterized, Regions};
    use crate::core::BindingId;

    struct Parameters(Vec<BindingId>);

    impl Parameterized for Parameters {
        fn parameter_bindings(&self) -> impl Iterator<Item = BindingId> + Clone + '_ {
            self.0.iter().copied()
        }
    }

    #[test]
    #[should_panic(expected = "the emitter reads a region the ownership stage did not record")]
    fn reading_a_role_the_ownership_stage_did_not_record_panics() {
        let lambda = Parameters(vec![BindingId::from_index(1)]);
        let _ = Regions::default().of(ParameterRole::HeldByResult, &lambda);
    }

    #[test]
    fn reading_a_recorded_role_returns_its_parameters() {
        let held = BindingId::from_index(1);
        let lambda = Parameters(vec![held, BindingId::from_index(2)]);
        let mut regions = Regions::default();
        regions.record(
            ParameterRole::HeldByResult,
            &lambda,
            FxHashSet::from_iter([held]),
        );
        assert_eq!(
            regions.of(ParameterRole::HeldByResult, &lambda),
            FxHashSet::from_iter([held])
        );
    }
}
