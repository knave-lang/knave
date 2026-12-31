use rustc_hash::FxHashMap;

use super::content_lenders::ContentLenders;
use super::covered_definition::CoveredDefinition;
use super::function_lending::FunctionLending;
use super::lambda_flows::{FunctionFlows, LambdaFlows};
use super::left_out_parameters::LeftOutParameters;
use super::region_rules::RegionRules;
use super::result_borrows::ResultBorrows;
use super::result_held_parameters::ResultHeldParameters;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, ParameterRole, RecordedClosures, Regions, ResultRegions, StoredFlows, Type,
    TypedExprKind, TypedLambda, TypedProgram,
};

pub(super) struct RegionRecord<'a> {
    program: &'a TypedProgram,
    flows: &'a ResultBorrows<'a>,
    lending: FunctionLending<'a>,
    held: ResultHeldParameters<'a>,
    left_out: LeftOutParameters<'a>,
    content: ContentLenders<'a>,
    regions: Regions,
}

impl<'a> RegionRecord<'a> {
    const CROSSED_BY_A_STORED_REFERENCE: usize = 0;

    pub(super) fn new(
        program: &'a TypedProgram,
        definitions: &'a DefinitionTable<'a>,
        flows: &'a ResultBorrows<'a>,
    ) -> Self {
        Self {
            program,
            flows,
            lending: FunctionLending::new(flows, definitions),
            held: ResultHeldParameters::new(program, definitions),
            left_out: LeftOutParameters::new(program),
            content: ContentLenders::new(flows, definitions),
            regions: Regions::default(),
        }
    }

    pub(super) fn of(mut self, covered: &[CoveredDefinition]) -> Regions {
        for definition in covered {
            self.definition(definition);
        }
        self.regions
    }

    fn definition(&mut self, covered: &CoveredDefinition) {
        if let TypedExprKind::Fn(lambda) = &covered.definition.value.kind
            && !lambda.params.is_empty()
        {
            self.function(covered.definition.binding, lambda);
        }
        let recorded = RecordedClosures::new(self.program);
        for closure in &covered.closures {
            if recorded.includes(closure.ty) {
                self.lambda(closure.lambda, self.flows.analyse(closure.lambda));
            }
        }
    }

    fn function(&mut self, function: BindingId, lambda: &TypedLambda) {
        let FunctionFlows {
            flows,
            reassigned_parameters,
        } = self.flows.analyse_function(function, lambda);
        self.regions.record(
            ParameterRole::SharesFunctionArgument,
            lambda,
            self.lending.sharing(function, lambda),
        );
        let lending_content = self.content.among(&flows.flows, lambda);
        self.regions
            .record(ParameterRole::LendsContentAlone, lambda, lending_content);
        self.lambda(lambda, flows);
        let shared = self.flows.analyse_shared_arguments(lambda);
        self.regions
            .record(ParameterRole::FlowsThroughSharedArguments, lambda, shared);
        self.regions
            .record(ParameterRole::HeldByResult, lambda, self.held.of(lambda));
        let kept = ResultRegions::of(&self.regions, lambda).kept();
        self.regions.record(
            ParameterRole::LeftOutOfResult,
            lambda,
            self.left_out.of(lambda, &kept),
        );
        self.regions
            .record(ParameterRole::Reassigned, lambda, reassigned_parameters);
        let stores = self.flows.stores_of(function);
        let stored = &stores.flows;
        self.regions
            .record(ParameterRole::StoredValue, lambda, stored.values().clone());
        self.regions.record(
            ParameterRole::LookedUpKey,
            lambda,
            stored.looked_up_keys().clone(),
        );
        self.regions
            .record_store_targets(lambda, &Self::store_targets(stored, lambda));
    }

    fn store_targets(stored: &StoredFlows, lambda: &TypedLambda) -> FxHashMap<BindingId, usize> {
        (stored.crossed_references_by_target().iter())
            .map(|(target, crossed)| {
                if Self::stores_whole(stored, lambda, *target) {
                    (*target, Self::CROSSED_BY_A_STORED_REFERENCE)
                } else {
                    (*target, *crossed)
                }
            })
            .collect()
    }

    fn stores_whole(stored: &StoredFlows, lambda: &TypedLambda, target: BindingId) -> bool {
        stored.values().contains(&target)
            && (lambda.params.iter())
                .any(|param| param.binding == target && !matches!(param.ty, Type::Mut(..)))
    }

    fn lambda(&mut self, lambda: &TypedLambda, flows: LambdaFlows) {
        self.regions
            .record(ParameterRole::FlowsToResult, lambda, flows.flows);
        self.regions
            .record(ParameterRole::HigherRanked, lambda, flows.higher_ranked);
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use crate::ownership::ReachSearch;
    use crate::types::{DefinitionTable, ParameterRole};

    struct SumFixture {
        checked: CheckedProgram,
    }

    impl SumFixture {
        const CALLED: &str = "(defn main () (println (sum (vec 1 2))))";

        const PASSED_AS_VALUE: &str = "
            (defn apply (f items) (f items))
            (defn main () (println (apply sum (vec 1 2))))";

        const SUM: &str = "sum";

        fn of(source: &str) -> Self {
            Self {
                checked: CheckedProgram::of(source),
            }
        }

        fn region_analysis_reaches_sum(&self) -> bool {
            let program = self.checked.program();
            let definitions = DefinitionTable::of(program);
            ReachSearch::of_main_and_user_definitions(program, &definitions)
                .from_user_definitions
                .contains(&self.checked.binding(Self::SUM))
        }

        fn sum_regions(&self) -> Vec<Vec<&str>> {
            let sum = self.checked.lambda(Self::SUM);
            let regions = &self.checked.program().ownership.regions;
            let store_targets = regions.crossed_references_by_target(sum).into_keys();
            Self::every_role()
                .map(|role| regions.of(role, sum))
                .chain([store_targets.collect()])
                .map(|parameters| self.checked.parameter_names(sum, &parameters))
                .collect()
        }

        fn every_role() -> impl Iterator<Item = ParameterRole> {
            std::iter::successors(Some(ParameterRole::FlowsToResult), |role| {
                Self::role_after(*role)
            })
        }

        fn role_after(role: ParameterRole) -> Option<ParameterRole> {
            match role {
                ParameterRole::FlowsToResult => Some(ParameterRole::FlowsThroughSharedArguments),
                ParameterRole::FlowsThroughSharedArguments => Some(ParameterRole::HeldByResult),
                ParameterRole::HeldByResult => Some(ParameterRole::LeftOutOfResult),
                ParameterRole::LeftOutOfResult => Some(ParameterRole::LendsContentAlone),
                ParameterRole::LendsContentAlone => Some(ParameterRole::HigherRanked),
                ParameterRole::HigherRanked => Some(ParameterRole::Reassigned),
                ParameterRole::Reassigned => Some(ParameterRole::StoredValue),
                ParameterRole::StoredValue => Some(ParameterRole::LookedUpKey),
                ParameterRole::LookedUpKey => Some(ParameterRole::SharesFunctionArgument),
                ParameterRole::SharesFunctionArgument => None,
            }
        }
    }

    #[test]
    fn the_regions_of_sum_do_not_depend_on_whether_sum_is_called_or_passed_as_a_value() {
        let called = SumFixture::of(SumFixture::CALLED);
        let passed = SumFixture::of(SumFixture::PASSED_AS_VALUE);
        assert!(called.region_analysis_reaches_sum() && passed.region_analysis_reaches_sum());
        assert_eq!(called.sum_regions(), passed.sum_regions());
    }
}
