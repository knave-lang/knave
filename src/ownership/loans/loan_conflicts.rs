use rustc_hash::FxHashSet;

use super::body_walk::BodyWalk;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_rules::LoanRules;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::definition_refusals::DefinitionRefusals;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::{TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::of(program),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> Vec<DefinitionRefusals<'p>> {
        let mut reported_spans = FxHashSet::default();
        self.user_functions()
            .map(|(definition, lambda)| DefinitionRefusals {
                definition,
                diagnostics: self
                    .body_conflicts(lambda, ParameterOwner::Function, labeled)
                    .into_iter()
                    .filter(|diagnostic| reported_spans.insert(diagnostic.primary().span()))
                    .collect(),
            })
            .filter(|refusals| !refusals.diagnostics.is_empty())
            .collect()
    }

    fn user_functions(&self) -> impl Iterator<Item = (&'p TypedDefinition, &'p TypedLambda)> + '_ {
        self.program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((definition, lambda.as_ref())),
                _ => None,
            })
    }

    fn body_conflicts(
        &self,
        lambda: &'p TypedLambda,
        owner: ParameterOwner,
        labeled: &LabeledSpans,
    ) -> Vec<Diagnostic> {
        let facts = BodyWalk::new(&self.rules).walk(lambda);
        let mut pairs = FxHashSet::default();
        let mut diagnostics: Vec<Diagnostic> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| conflict.diagnostic(&self.program.bindings))
            .collect();
        let owned = OwnedValues::new(lambda, owner);
        diagnostics.extend(EscapingLoans::new(&facts, owned).diagnostics(labeled));
        for closure in facts.closures() {
            diagnostics.extend(self.body_conflicts(
                closure.lambda(),
                ParameterOwner::Closure,
                labeled,
            ));
        }
        diagnostics
    }
}
