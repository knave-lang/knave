use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::checked_body::CheckedBody;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::LoanProblem;
use super::loan_report::LoanReport;
use super::returned_temporaries::ReturnedTemporaries;
use super::walk_rules::WalkRules;
use crate::types::TypedProgram;

pub struct FunctionCheck<'c> {
    pub program: &'c TypedProgram,
    pub places: WalkRules<'c>,
    pub temporaries: ReturnedTemporaries<'c>,
    pub labeled: &'c LabeledSpans,
}

impl FunctionCheck<'_> {
    pub fn check(&self, body: &CheckedBody<'_>, report: &mut LoanReport) {
        let facts = BodyWalk::new(&self.places).walk(body.lambda());
        report.problems.extend(self.conflicts(&facts));
        let escaping = EscapingLoans::new(&facts, body.owned_values());
        report.problems.extend(escaping.problems(self.labeled));
        report
            .escaped_temporaries
            .extend(self.temporaries.of(body, &facts));
        for closure in facts.closures() {
            self.check(&body.closure(closure.lambda()), report);
        }
    }

    fn conflicts(&self, facts: &BodyFacts<'_>) -> Vec<LoanProblem> {
        let mut pairs = FxHashSet::default();
        facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(self.labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| LoanProblem::conflict(conflict.diagnostic(&self.program.bindings)))
            .collect()
    }
}
