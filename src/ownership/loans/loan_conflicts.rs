use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_report::LoanReport;
use super::loan_rules::LoanRules;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::dropped_temporaries::DroppedTemporaries;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::types::{TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
    constants: PromotedConstants<'p>,
}

struct CheckedBody<'p> {
    lambda: &'p TypedLambda,
    owner: ParameterOwner,
    functions: Vec<&'p TypedLambda>,
}

impl<'p> CheckedBody<'p> {
    fn function(lambda: &'p TypedLambda) -> Self {
        Self {
            lambda,
            owner: ParameterOwner::Function,
            functions: vec![lambda],
        }
    }

    fn closure(&self, lambda: &'p TypedLambda) -> Self {
        Self {
            lambda,
            owner: ParameterOwner::Closure,
            functions: self.functions.iter().copied().chain([lambda]).collect(),
        }
    }

    fn owned_values(&self) -> OwnedValues<'p> {
        OwnedValues::new(self.lambda, self.owner)
    }

    fn dropped_temporaries(&self, constants: PromotedConstants<'p>) -> DroppedTemporaries<'p> {
        DroppedTemporaries::new(self.functions.clone(), constants)
    }
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::of(program),
            constants: PromotedConstants::new(program),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanReport {
        let mut report = LoanReport::default();
        for lambda in self.user_functions() {
            self.check_body(CheckedBody::function(lambda), labeled, &mut report);
        }
        let mut reported_spans = FxHashSet::default();
        report
            .conflicts
            .retain(|diagnostic| reported_spans.insert(diagnostic.primary().span()));
        report
    }

    fn user_functions(&self) -> impl Iterator<Item = &'p TypedLambda> + '_ {
        self.program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
    }

    fn check_body(&self, body: CheckedBody<'p>, labeled: &LabeledSpans, report: &mut LoanReport) {
        let facts = BodyWalk::new(&self.rules).walk(body.lambda);
        report.conflicts.extend(self.conflicts(&facts, labeled));
        let escaping = EscapingLoans::new(
            &facts,
            body.owned_values(),
            body.dropped_temporaries(self.constants),
        );
        report.conflicts.extend(escaping.of_places(labeled));
        report.escaped_temporaries.extend(escaping.of_temporaries());
        for closure in facts.closures() {
            self.check_body(body.closure(closure.lambda()), labeled, report);
        }
    }

    fn conflicts(&self, facts: &BodyFacts<'_>, labeled: &LabeledSpans) -> Vec<Diagnostic> {
        let mut pairs = FxHashSet::default();
        facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| conflict.diagnostic(&self.program.bindings))
            .collect()
    }
}
