use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::closures::ClosureForms;
use crate::types::passing::{ParameterRole, Parameterized};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Analysis {
    Role(ParameterRole),
    StoreTargets,
}

#[derive(Default)]
pub struct Regions {
    parameters: FxHashMap<ParameterRole, FxHashSet<BindingId>>,
    crossed_references_by_target: FxHashMap<BindingId, usize>,
    closure_forms: ClosureForms,
    #[cfg(debug_assertions)]
    analysed: FxHashMap<Analysis, FxHashSet<BindingId>>,
}

impl Regions {
    pub fn record(
        &mut self,
        role: ParameterRole,
        lambda: &impl Parameterized,
        parameters: FxHashSet<BindingId>,
    ) {
        self.mark_analysed(Analysis::Role(role), lambda);
        if parameters.is_empty() {
            return;
        }
        self.parameters.entry(role).or_default().extend(parameters);
    }

    pub fn of(&self, role: ParameterRole, lambda: &impl Parameterized) -> FxHashSet<BindingId> {
        self.assert_analysed(Analysis::Role(role), lambda);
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

    pub fn record_store_targets(
        &mut self,
        lambda: &impl Parameterized,
        crossed_references_by_target: &FxHashMap<BindingId, usize>,
    ) {
        self.mark_analysed(Analysis::StoreTargets, lambda);
        self.crossed_references_by_target
            .extend(crossed_references_by_target);
    }

    pub fn crossed_references_by_target(
        &self,
        lambda: &impl Parameterized,
    ) -> FxHashMap<BindingId, usize> {
        self.assert_analysed(Analysis::StoreTargets, lambda);
        lambda
            .parameter_bindings()
            .filter_map(|binding| {
                let crossed = self.crossed_references_by_target.get(&binding)?;
                Some((binding, *crossed))
            })
            .collect()
    }

    #[cfg(debug_assertions)]
    fn mark_analysed(&mut self, analysis: Analysis, lambda: &impl Parameterized) {
        self.analysed
            .entry(analysis)
            .or_default()
            .extend(lambda.parameter_bindings());
    }

    #[cfg(not(debug_assertions))]
    fn mark_analysed(&mut self, _analysis: Analysis, _lambda: &impl Parameterized) {}

    #[cfg(debug_assertions)]
    fn assert_analysed(&self, analysis: Analysis, lambda: &impl Parameterized) {
        let analysed = self.analysed.get(&analysis);
        assert!(
            lambda
                .parameter_bindings()
                .all(|parameter| analysed.is_some_and(|analysed| analysed.contains(&parameter))),
            "the emitter reads a region the ownership stage did not record"
        );
    }

    #[cfg(not(debug_assertions))]
    fn assert_analysed(&self, _analysis: Analysis, _lambda: &impl Parameterized) {}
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
    #[should_panic(expected = "the emitter reads a region the ownership stage did not record")]
    fn reading_store_targets_the_ownership_stage_did_not_record_panics() {
        let lambda = Parameters(vec![BindingId::from_index(1)]);
        let _ = Regions::default().crossed_references_by_target(&lambda);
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
