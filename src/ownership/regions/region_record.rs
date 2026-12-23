use rustc_hash::{FxHashMap, FxHashSet};

use super::closure_ties::ClosureTies;
use super::lambda_flows::{FunctionFlows, LambdaFlows};
use super::left_out_parameters::LeftOutParameters;
use super::lending_closures::LendingClosures;
use super::meeting_values::MeetingValues;
use super::region_rules::RegionRules;
use super::result_borrows::ResultBorrows;
use super::result_held_parameters::ResultHeldParameters;
use crate::core::BindingId;
use crate::ownership::aliases::LetAliases;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{
    BorrowingTypes, DefinitionTable, ParameterRole, RecordedClosures, Regions, ResultRegions, Type,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};

pub struct RegionRecord<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    analysis: ResultBorrows<'a>,
    held: ResultHeldParameters<'a>,
    left_out: LeftOutParameters<'a>,
    regions: Regions,
    lending: LendingClosures,
}

struct BorrowingClosure<'e> {
    lambda: &'e TypedLambda,
    ty: &'e Type,
}

impl RegionRecord<'_> {
    pub fn of(
        program: &TypedProgram,
        definitions: &DefinitionTable<'_>,
        covered: &FxHashSet<BindingId>,
    ) -> (Regions, LendingClosures) {
        let mut record = RegionRecord {
            program,
            definitions,
            analysis: ResultBorrows::new(program, definitions),
            held: ResultHeldParameters::new(program, definitions),
            left_out: LeftOutParameters::new(program),
            regions: Regions::default(),
            lending: LendingClosures::default(),
        };
        for definition in covered
            .iter()
            .filter_map(|binding| definitions.definition(*binding))
        {
            record.definition(definition);
        }
        (record.regions, record.lending)
    }

    fn definition(&mut self, definition: &TypedDefinition) {
        if let TypedExprKind::Fn(lambda) = &definition.value.kind
            && !lambda.params.is_empty()
        {
            self.function(definition.binding, lambda);
        }
        let mut closures = Vec::new();
        for child in definition.value.children() {
            self.collect_borrowing_closures(child, &mut closures);
        }
        if !closures.is_empty() {
            self.closures(definition, &closures);
        }
    }

    fn collect_borrowing_closures<'e>(
        &self,
        expr: &'e TypedExpr,
        closures: &mut Vec<BorrowingClosure<'e>>,
    ) {
        for child in expr.children() {
            self.collect_borrowing_closures(child, closures);
        }
        if let TypedExprKind::Fn(lambda) = &expr.kind
            && !lambda.params.is_empty()
            && self.may_return_borrow(&expr.ty)
        {
            closures.push(BorrowingClosure {
                lambda,
                ty: &expr.ty,
            });
        }
    }

    fn may_return_borrow(&self, closure: &Type) -> bool {
        matches!(closure, Type::Function(_, _, result)
            if BorrowingTypes::of(self.program).keeps_borrow(result))
            || RecordedClosures::new(self.program).includes(closure)
    }

    fn closures(&mut self, definition: &TypedDefinition, closures: &[BorrowingClosure<'_>]) {
        for closure in closures {
            if RecordedClosures::new(self.program).includes(closure.ty) {
                self.lambda(closure.lambda, self.analysis.analyse(closure.lambda));
            }
        }
        let aliases = LetAliases::unannotated_in(&definition.value);
        let ties = ClosureTies::new(&self.analysis, &aliases, self.definitions);
        let meeting =
            MeetingValues::in_value(self.definitions, self.program, &aliases).of(&definition.value);
        let names = Self::names_by_closure(&aliases);
        for closure in closures {
            let Some(name) = names.get(&LambdaAddress::of(closure.lambda)) else {
                continue;
            };
            let parameters = ties.of(closure.lambda, closure.ty, &self.lending);
            if meeting.include(*name, closure.ty) {
                self.lending.add_meeting(definition.binding, &parameters);
            } else {
                self.lending.add(definition.binding, &parameters);
            }
        }
    }

    fn names_by_closure(aliases: &LetAliases) -> FxHashMap<LambdaAddress, BindingId> {
        aliases
            .entries()
            .filter_map(|(name, bound)| match &bound.kind {
                TypedExprKind::Fn(closure) => Some((LambdaAddress::of(closure), name)),
                _ => None,
            })
            .collect()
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
            Self::every_role()
                .map(|role| self.checked.parameter_names(sum, &regions.of(role, sum)))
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
                ParameterRole::StoredValue => Some(ParameterRole::StoredTarget),
                ParameterRole::StoredTarget => None,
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
