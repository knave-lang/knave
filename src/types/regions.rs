use rustc_hash::{FxHashMap, FxHashSet};

use super::parameterized::Parameterized;
use super::passing::ParameterRole;
use super::stored_flows::StoredFlows;
use crate::core::BindingId;

#[derive(Default)]
pub struct Regions {
    parameters: FxHashMap<ParameterRole, FxHashSet<BindingId>>,
    tied: FxHashSet<BindingId>,
    lent_by_closure: FxHashMap<BindingId, Vec<usize>>,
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

    pub fn record_tied(&mut self, parameters: FxHashSet<BindingId>) {
        self.tied.extend(parameters);
    }

    pub fn tied(&self, closure: &impl Parameterized) -> FxHashSet<BindingId> {
        closure
            .parameter_bindings()
            .filter(|binding| self.tied.contains(binding))
            .collect()
    }

    pub fn record_bound_closure(&mut self, name: BindingId, closure: &impl Parameterized) {
        let lent: Vec<usize> = closure
            .parameter_bindings()
            .enumerate()
            .filter(|(_, binding)| self.tied.contains(binding))
            .map(|(position, _)| position)
            .collect();
        if !lent.is_empty() {
            self.lent_by_closure.insert(name, lent);
        }
    }

    pub fn lent_by_closure(&self, closure: BindingId) -> Option<&[usize]> {
        self.lent_by_closure.get(&closure).map(Vec::as_slice)
    }

    pub fn stored(&self, lambda: &impl Parameterized) -> StoredFlows {
        StoredFlows {
            values: self.of(ParameterRole::StoredValue, lambda),
            targets: self.of(ParameterRole::StoredTarget, lambda),
        }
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
