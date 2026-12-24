use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::borrow_origin::BorrowOrigin;
use super::kept_captures::KeptCaptures;
use super::known_limit_problems::KnownLimitProblems;
use super::loan_rules::LoanRules;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::cautious_ties::CautiousTies;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::method_definitions::MethodDefinitions;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::shared_referents::SharedReferents;
use crate::ownership::signature_ties::SignatureTies;
use crate::types::{TypedDefinition, TypedLambda, TypedProgram};

pub struct KnownLimits<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
    methods: MethodDefinitions,
}

impl<'p> KnownLimits<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        let rules = LoanRules::new(program, CautiousTies::new(program), EveryBorrowKept);
        Self {
            program,
            rules,
            methods: MethodDefinitions::of(program),
        }
    }

    pub fn check(&self) -> Vec<Diagnostic> {
        let mut reported_spans = FxHashSet::default();
        self.user_definitions()
            .flat_map(|definition| self.of_definition(definition))
            .filter(|diagnostic| reported_spans.insert(diagnostic.primary().span()))
            .collect()
    }

    fn user_definitions(&self) -> impl Iterator<Item = &'p TypedDefinition> + '_ {
        self.program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
    }

    fn of_definition(&self, definition: &'p TypedDefinition) -> Vec<Diagnostic> {
        let Some(lambda) = definition.value.lambda_value() else {
            return Vec::new();
        };
        let facts = BodyWalk::new(&self.rules).walk(lambda);
        let mut diagnostics = self.untied(definition, lambda, &facts);
        diagnostics.extend(self.of_body(lambda, ParameterOwner::Function, &facts));
        diagnostics
    }

    fn of_body(
        &self,
        lambda: &'p TypedLambda,
        owner: ParameterOwner,
        facts: &BodyFacts<'_>,
    ) -> Vec<Diagnostic> {
        let conflicts = facts.conflicts();
        let mut diagnostics: Vec<Diagnostic> = conflicts
            .iter()
            .map(|conflict| conflict.known_limit(&self.program.bindings))
            .collect();
        diagnostics.extend(self.outliving(lambda, owner, facts));
        for closure in facts.closures() {
            let body = BodyWalk::new(&self.rules).walk(closure.lambda());
            diagnostics.extend(self.of_body(closure.lambda(), ParameterOwner::Closure, &body));
        }
        diagnostics
    }

    fn outliving(
        &self,
        lambda: &TypedLambda,
        owner: ParameterOwner,
        facts: &BodyFacts<'_>,
    ) -> Vec<Diagnostic> {
        let owned = OwnedValues::new(lambda, owner);
        let parameters: FxHashSet<BindingId> = (lambda.params.iter())
            .map(|parameter| parameter.binding)
            .collect();
        facts
            .origins()
            .places_outliving_the_function(&parameters)
            .into_iter()
            .filter_map(|lent| {
                let dropped = owned.of(lent.root())?;
                let bindings = &self.program.bindings;
                Some(KnownLimitProblems::outlives_the_function(
                    lent, &dropped, bindings,
                ))
            })
            .collect()
    }

    fn untied(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
        facts: &BodyFacts<'_>,
    ) -> Vec<Diagnostic> {
        if self.methods.contains(definition.binding) {
            return Vec::new();
        }
        let SignatureTies::Named(tied) = SignatureTies::of(self.program, definition, lambda) else {
            return Vec::new();
        };
        let Some(result) = lambda.body.tail().map(|tail| &tail.ty) else {
            return Vec::new();
        };
        let reached = Self::values_in_the_result(facts);
        let referents = SharedReferents::new(self.program);
        (lambda.params.iter().enumerate())
            .filter(|(position, _)| !tied.contains(position))
            .filter(|(_, parameter)| reached.contains(&parameter.binding))
            .filter(|(_, parameter)| referents.may_pass(&parameter.ty, result))
            .map(|(_, parameter)| {
                let bindings = &self.program.bindings;
                KnownLimitProblems::untied(
                    bindings.get(parameter.binding).name(),
                    parameter.span,
                    bindings.get(definition.binding).name(),
                )
            })
            .collect()
    }

    fn values_in_the_result(facts: &BodyFacts<'_>) -> FxHashSet<BindingId> {
        let mut reached = FxHashSet::default();
        let mut pending = Self::held(facts.origins().of_result());
        while let Some(value) = pending.pop() {
            if reached.insert(value) {
                let origins = facts.origins().of_binding(value, KeptCaptures::All);
                pending.extend(Self::held(origins));
            }
        }
        reached
    }

    fn held(origins: Vec<BorrowOrigin>) -> Vec<BindingId> {
        (origins.into_iter())
            .filter_map(|origin| match origin {
                BorrowOrigin::Held(value) => Some(value.binding()),
                BorrowOrigin::Lent(..) => None,
            })
            .collect()
    }
}
