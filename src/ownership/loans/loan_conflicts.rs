use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_findings::BodyFindings;
use super::checked_body::CheckedBody;
use super::closure_sources::ClosureSources;
use super::escaping_loans::EscapingLoans;
use super::kept_names::KeptNames;
use super::known_source::KnownSource;
use super::labeled_spans::LabeledSpans;
use super::loan_conflict::LoanConflict;
use super::loan_findings::LoanFindings;
use super::loan_problems::LoanProblem;
use super::loan_rules::LoanRules;
use crate::core::BindingId;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::result_ties::ResultTies;
use crate::types::{DefinitionTable, ProgramDefinitions, TypedProgram};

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
            .filter_map(|conflict| self.problem(conflict, &facts, body))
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
    ) -> Option<LoanProblem> {
        let diagnostic = conflict.diagnostic(&self.program.bindings);
        if !conflict.depends_on_emitted_closure_kinds() {
            return Some(LoanProblem::conflict(diagnostic));
        }
        let source = self.known_source_behind(conflict, facts, body)?;
        Some(LoanProblem::over_closures_from(source, diagnostic))
    }

    fn known_source_behind(
        &self,
        conflict: &LoanConflict<'_>,
        facts: &BodyFacts<'_>,
        body: &CheckedBody<'p>,
    ) -> Option<KnownSource> {
        let types = self.rules.borrow_holding_types();
        let definitions = DefinitionTable::of(self.program);
        let sources = ClosureSources::in_definition(body.definition(), types, definitions);
        (facts.closures().iter())
            .filter(|closure| conflict.is_over_a_capture_of(closure))
            .map(|closure| sources.known_behind(closure.lambda()))
            .try_fold(KnownSource::Written, |known, source| {
                Some(known.max(source?))
            })
    }

    fn kept_arm_binders(&self, facts: &BodyFacts<'_>) -> FxHashSet<BindingId> {
        let kept_names = KeptNames::from(&self.rules);
        (facts.origins().outlived_arm_binders())
            .filter(|outlived| kept_names.admit(outlived))
            .map(|outlived| outlived.binding())
            .collect()
    }
}
