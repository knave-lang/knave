use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_reports::LoanReports;
use super::loan_rules::LoanRules;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::outlived_value_problems::OutlivedValueProblems;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::new(program, ResultTies::new(program), EveryBorrowKept),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanReports {
        self.user_functions()
            .map(|lambda| self.body_reports(lambda, ParameterOwner::Function, labeled))
            .fold(LoanReports::default(), LoanReports::merged)
            .reported_once()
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

    fn body_reports(
        &self,
        lambda: &'p TypedLambda,
        owner: ParameterOwner,
        labeled: &LabeledSpans,
    ) -> LoanReports {
        let facts = BodyWalk::new(&self.rules).walk(lambda);
        let mut pairs = FxHashSet::default();
        let mut conflicts: Vec<Diagnostic> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| conflict.diagnostic(&self.program.bindings))
            .collect();
        let owned = OwnedValues::new(lambda, owner);
        conflicts.extend(EscapingLoans::new(&facts, owned).diagnostics(labeled));
        let reports = LoanReports {
            conflicts,
            dropped_values: self.dropped_values(&facts, owned),
        };
        (facts.closures().iter())
            .map(|closure| self.body_reports(closure.lambda(), ParameterOwner::Closure, labeled))
            .fold(reports, LoanReports::merged)
    }

    fn dropped_values(&self, facts: &BodyFacts<'_>, owned: OwnedValues<'_>) -> Vec<Diagnostic> {
        let problems = OutlivedValueProblems::new(&self.program.bindings);
        let outliving = facts.outliving();
        let returned = outliving.returned_temporaries().into_iter();
        let kept = outliving.kept_temporaries().into_iter();
        let stored = outliving.places_stored_outside().into_iter();
        (returned.map(|temporary| problems.returned(temporary)))
            .chain(kept.map(|kept| problems.kept(&kept)))
            .chain(stored.filter_map(|stored| {
                let dropped = owned.of(stored.place.root())?;
                Some(problems.stored(&stored, &dropped))
            }))
            .collect()
    }
}
