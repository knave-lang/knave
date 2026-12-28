use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_findings::BodyFindings;
use super::checked_body::CheckedBody;
use super::escaping_loans::EscapingLoans;
use super::kept_names::KeptNames;
use super::labeled_spans::LabeledSpans;
use super::loan_conflict::LoanConflict;
use super::loan_findings::LoanFindings;
use super::loan_problems::LoanProblem;
use super::loan_rules::LoanRules;
use super::written_closures::WrittenClosures;
use crate::core::BindingId;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::result_ties::ResultTies;
use crate::types::{ProgramDefinitions, TypedProgram};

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

    pub fn check(&self, labeled: &LabeledSpans) -> LoanFindings {
        self.user_functions()
            .map(|function| self.body_findings(&function, labeled))
            .fold(BodyFindings::default(), BodyFindings::merged)
            .into()
    }

    fn user_functions(&self) -> impl Iterator<Item = CheckedBody<'p>> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(CheckedBody::of_function)
    }

    fn body_findings(&self, body: &CheckedBody<'p>, labeled: &LabeledSpans) -> BodyFindings {
        let facts = body.facts(&self.rules);
        let mut pairs = FxHashSet::default();
        let mut problems: Vec<LoanProblem> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| self.problem(conflict, &facts, body))
            .collect();
        problems.extend(EscapingLoans::new(&facts, body).problems(labeled));
        let findings = BodyFindings {
            problems,
            kept_arm_binders: self.kept_arm_binders(&facts),
        };
        (facts.closures().iter())
            .map(|closure| self.body_findings(&body.of_closure(closure.lambda()), labeled))
            .fold(findings, BodyFindings::merged)
    }

    fn problem(
        &self,
        conflict: &LoanConflict<'_>,
        facts: &BodyFacts<'_>,
        body: &CheckedBody<'p>,
    ) -> LoanProblem {
        let diagnostic = conflict.diagnostic(&self.program.bindings);
        if !conflict.depends_on_emitted_closure_kinds() {
            LoanProblem::conflict(diagnostic)
        } else if self.is_among_written_closures(conflict, facts, body) {
            LoanProblem::until_confirmed(diagnostic)
        } else {
            LoanProblem::until_kinds_are_emitted(diagnostic)
        }
    }

    fn is_among_written_closures(
        &self,
        conflict: &LoanConflict<'_>,
        facts: &BodyFacts<'_>,
        body: &CheckedBody<'p>,
    ) -> bool {
        let types = self.rules.borrow_holding_types();
        let written = WrittenClosures::in_definition(body.definition(), types);
        (facts.closures().iter())
            .filter(|closure| conflict.is_over_a_capture_of(closure))
            .all(|closure| written.are_all_behind(closure.lambda()))
    }

    fn kept_arm_binders(&self, facts: &BodyFacts<'_>) -> FxHashSet<BindingId> {
        let kept_names = KeptNames::from(&self.rules);
        (facts.origins().outlived_arm_binders())
            .filter(|outlived| kept_names.admit(outlived))
            .map(|outlived| outlived.binding())
            .collect()
    }
}
