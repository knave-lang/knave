use rustc_hash::FxHashSet;

use super::covered_definition::CoveredDefinition;
use super::covered_functions::CoveredFunctions;
use super::function_lending::FunctionLending;
use super::lambda_flows::{FunctionFlows, LambdaFlows};
use super::left_out_parameters::LeftOutParameters;
use super::region_rules::RegionRules;
use super::result_borrows::ResultBorrows;
use super::result_held_parameters::ResultHeldParameters;
use super::tied_parameters::TiedParameters;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, ParameterRole, RecordedClosures, Regions, ResultRegions, TypedExprKind,
    TypedLambda, TypedProgram,
};

pub(super) struct RegionRecord<'a> {
    program: &'a TypedProgram,
    flows: &'a ResultBorrows<'a>,
    lending: FunctionLending<'a>,
    held: ResultHeldParameters<'a>,
    left_out: LeftOutParameters<'a>,
    regions: Regions,
}

impl<'a> RegionRecord<'a> {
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
            regions: Regions::default(),
        }
    }

    pub(super) fn of(
        mut self,
        covered: &[CoveredDefinition],
        functions: &CoveredFunctions<'_>,
    ) -> Regions {
        let mut borrowing = Vec::new();
        for definition in covered {
            self.definition(definition);
            borrowing.extend(
                (definition.definition.value.lambda_value())
                    .filter(|lambda| Self::takes_a_reference(lambda)),
            );
        }
        self.lending_content_alone(functions, &borrowing);
        self.regions
    }

    fn takes_a_reference(lambda: &TypedLambda) -> bool {
        (lambda.params.iter()).any(|parameter| parameter.ty.is_reference())
    }

    fn lending_content_alone(
        &mut self,
        functions: &CoveredFunctions<'_>,
        borrowing: &[&TypedLambda],
    ) {
        let alone = TiedParameters::new(self.program, functions, &self.regions)
            .lending_content_alone_in(borrowing);
        for (lambda, parameters) in alone {
            (self.regions).record(ParameterRole::LendsContentAlone, lambda, parameters);
        }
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
            .record_store_targets(lambda, stored.targets().crossed_references());
        self.regions.record(
            ParameterRole::Rearranged,
            lambda,
            stored.targets().rearranged(),
        );
        self.regions.record(
            ParameterRole::LendsContentAlone,
            lambda,
            FxHashSet::default(),
        );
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
                ParameterRole::LeftOutOfResult => Some(ParameterRole::HigherRanked),
                ParameterRole::HigherRanked => Some(ParameterRole::Reassigned),
                ParameterRole::Reassigned => Some(ParameterRole::StoredValue),
                ParameterRole::StoredValue => Some(ParameterRole::LookedUpKey),
                ParameterRole::LookedUpKey => Some(ParameterRole::Rearranged),
                ParameterRole::Rearranged => Some(ParameterRole::LendsContentAlone),
                ParameterRole::LendsContentAlone => Some(ParameterRole::SharesFunctionArgument),
                ParameterRole::SharesFunctionArgument => None,
            }
        }
    }

    struct StoringFixture;

    impl StoringFixture {
        fn stored_by(function: &str) -> Vec<String> {
            let checked = CheckedProgram::of(&format!("{function} (defn main () (do))"));
            let keep = checked.lambda("keep!");
            let stored = (checked.program().ownership.regions).of(ParameterRole::StoredValue, keep);
            (checked.parameter_names(keep, &stored).into_iter())
                .map(str::to_owned)
                .collect()
        }
    }

    #[test]
    fn a_changed_parameter_does_not_store_its_own_value() {
        let stored = StoringFixture::stored_by(
            "(defn keep! ((changed (mut (option (ref str)))) (next (option (ref str))))
               (set! changed (if (= 1 1) (deref changed) next)))",
        );
        assert_eq!(stored, ["next"]);
    }

    #[test]
    fn a_value_that_only_a_local_keeps_is_stored() {
        let stored = StoringFixture::stored_by(
            "(defn keep! ((text (option (ref str))))
               (local kept (vec (some \"a\")))
               (let (same (mut kept)) (set! (at same 0) text))
               (prn kept))",
        );
        assert_eq!(stored, ["text"]);
    }

    #[test]
    fn the_regions_of_sum_do_not_depend_on_whether_sum_is_called_or_passed_as_a_value() {
        let called = SumFixture::of(SumFixture::CALLED);
        let passed = SumFixture::of(SumFixture::PASSED_AS_VALUE);
        assert!(called.region_analysis_reaches_sum() && passed.region_analysis_reaches_sum());
        assert_eq!(called.sum_regions(), passed.sum_regions());
    }
}
