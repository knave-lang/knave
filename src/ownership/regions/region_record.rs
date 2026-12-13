use rustc_hash::FxHashSet;

use super::lambda_flows::{FunctionFlows, LambdaFlows};
use super::left_out_parameters::LeftOutParameters;
use super::region_rules::RegionRules;
use super::result_borrows::ResultBorrows;
use super::result_held_parameters::ResultHeldParameters;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, ParameterRole, RecordedClosures, Regions, ResultRegions, TypedDefinition,
    TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};

pub struct RegionRecord<'a> {
    program: &'a TypedProgram,
    analysis: ResultBorrows<'a>,
    held: ResultHeldParameters<'a>,
    left_out: LeftOutParameters<'a>,
    regions: Regions,
}

impl RegionRecord<'_> {
    pub fn of(
        program: &TypedProgram,
        definitions: &DefinitionTable<'_>,
        covered: &FxHashSet<BindingId>,
    ) -> Regions {
        let mut record = RegionRecord {
            program,
            analysis: ResultBorrows::new(program, definitions),
            held: ResultHeldParameters::new(program, definitions),
            left_out: LeftOutParameters::new(program),
            regions: Regions::default(),
        };
        for definition in covered
            .iter()
            .filter_map(|binding| definitions.definition(*binding))
        {
            record.definition(definition);
        }
        record.regions
    }

    fn definition(&mut self, definition: &TypedDefinition) {
        if let TypedExprKind::Fn(lambda) = &definition.value.kind
            && !lambda.params.is_empty()
        {
            self.function(definition.binding, lambda);
        }
        for child in definition.value.children() {
            self.borrowing_closures(child);
        }
    }

    fn borrowing_closures(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &expr.kind
            && !lambda.params.is_empty()
            && RecordedClosures::new(self.program).includes(&expr.ty)
        {
            self.lambda(lambda, self.analysis.analyse(lambda));
        }
        for child in expr.children() {
            self.borrowing_closures(child);
        }
    }

    fn function(&mut self, function: BindingId, lambda: &TypedLambda) {
        let FunctionFlows {
            flows,
            reassigned_parameters,
        } = self.analysis.analyse_function(function, lambda);
        self.lambda(lambda, flows);
        let shared = self.analysis.analyse_shared_arguments(lambda);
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
        let stored = self.analysis.stores_of(function).flows.clone();
        self.regions
            .record(ParameterRole::StoredValue, lambda, stored.values);
        self.regions
            .record(ParameterRole::StoredTarget, lambda, stored.targets);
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
    use crate::core::BindingId;
    use crate::ownership::OwnershipChecker;
    use crate::types::{ParameterRole, TypedExprKind, TypedLambda, TypedProgram, TypedSource};

    struct SumFixture {
        program: TypedProgram,
    }

    impl SumFixture {
        const CALLED: &str = "(defn main () (println (sum (vec 1 2))))";

        const PASSED_AS_VALUE: &str = "
            (defn apply (f items) (f items))
            (defn main () (println (apply sum (vec 1 2))))";

        const SUM: &str = "sum";

        const ROLES: [ParameterRole; 8] = [
            ParameterRole::FlowsToResult,
            ParameterRole::FlowsThroughSharedArguments,
            ParameterRole::HeldByResult,
            ParameterRole::LeftOutOfResult,
            ParameterRole::HigherRanked,
            ParameterRole::Reassigned,
            ParameterRole::StoredValue,
            ParameterRole::StoredTarget,
        ];

        fn of(source: &str) -> Self {
            let mut program = TypedSource::expand(source).typed();
            OwnershipChecker::check(&mut program).expect("the fixture checks");
            Self { program }
        }

        fn sum_regions(&self) -> Vec<Vec<&str>> {
            let sum = self.lambda(Self::SUM);
            Self::ROLES
                .iter()
                .map(|role| self.parameter_names(sum, *role))
                .collect()
        }

        fn parameter_names(&self, lambda: &TypedLambda, role: ParameterRole) -> Vec<&str> {
            let recorded = self.program.ownership.regions.of(role, lambda);
            lambda
                .params
                .iter()
                .filter(|param| recorded.contains(&param.binding))
                .map(|param| self.name(param.binding))
                .collect()
        }

        fn lambda(&self, function: &str) -> &TypedLambda {
            self.program
                .modules
                .iter()
                .flat_map(|module| &module.definitions)
                .filter(|definition| self.name(definition.binding) == function)
                .find_map(|definition| match &definition.value.kind {
                    TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                    _ => None,
                })
                .expect("the program reaches the function")
        }

        fn name(&self, binding: BindingId) -> &str {
            self.program.bindings.get(binding).name()
        }
    }

    #[test]
    fn the_regions_of_sum_do_not_depend_on_whether_sum_is_called_or_passed_as_a_value() {
        let called = SumFixture::of(SumFixture::CALLED);
        let passed = SumFixture::of(SumFixture::PASSED_AS_VALUE);
        assert_eq!(called.sum_regions(), passed.sum_regions());
    }
}
