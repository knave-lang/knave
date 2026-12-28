use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_findings::BodyFindings;
use super::body_walk::BodyWalk;
use super::checked_body::CheckedBody;
use super::kept_names::KeptNames;
use super::labeled_spans::LabeledSpans;
use super::loan_findings::LoanFindings;
use super::loan_problems::LoanProblem;
use super::loan_rules::LoanRules;
use super::outlived_borrows::OutlivedBorrows;
use super::side_by_side_borrows::SideBySideBorrows;
use super::undivided_ties::UndividedTies;
use crate::core::BindingId;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::result_ties::ResultTies;
use crate::types::owners::PlainDrop;
use crate::types::{ProgramDefinitions, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
    undivided: OnceCell<LoanRules<'p>>,
    plain_drop: PlainDrop<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::new(program, ResultTies::new(program), EveryBorrowKept),
            undivided: OnceCell::new(),
            plain_drop: PlainDrop::new(program),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanFindings {
        (ProgramDefinitions::new(self.program).judged_of_user())
            .map(|definition| self.body_findings(&CheckedBody::of(definition), labeled))
            .fold(BodyFindings::default(), BodyFindings::merged)
            .into()
    }

    fn body_findings(&self, body: &CheckedBody<'_>, labeled: &LabeledSpans) -> BodyFindings {
        let facts = body.facts(BodyWalk::new(&self.rules));
        let mut pairs = FxHashSet::default();
        let mut problems: Vec<LoanProblem> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| LoanProblem::conflict(conflict.diagnostic(&self.program.bindings)))
            .collect();
        problems.extend(body.escaping(&facts, labeled));
        let kept_arm_binders = if body.may_keep_arm_binders() {
            self.kept_arm_binders(&facts)
        } else {
            FxHashSet::default()
        };
        if !facts.outlived_loans().is_empty() || self.names_a_closure_of_one_lifetime(body) {
            problems.extend(self.outlived_borrows(body, &kept_arm_binders, labeled));
        }
        let findings = BodyFindings {
            problems,
            kept_arm_binders,
        };
        (facts.closures().iter())
            .map(|closure| self.body_findings(&body.closure(closure), labeled))
            .fold(findings, BodyFindings::merged)
    }

    fn names_a_closure_of_one_lifetime(&self, body: &CheckedBody<'_>) -> bool {
        let forms = self.program.ownership.regions.closure_forms();
        !forms.one_lifetime_positions.is_empty()
            && (body.definition().value.let_bindings())
                .any(|(name, _)| forms.one_lifetime_positions.contains_key(&name.binding))
    }

    fn kept_arm_binders(&self, facts: &BodyFacts<'_>) -> FxHashSet<BindingId> {
        let kept_names = KeptNames::new(
            self.program,
            &self.plain_drop,
            self.rules.borrow_holding_types(),
        );
        (facts.origins().outlived_arm_binders())
            .filter(|outlived| kept_names.admit(outlived))
            .map(|outlived| outlived.binding())
            .collect()
    }

    fn outlived_borrows(
        &self,
        body: &CheckedBody<'_>,
        kept: &FxHashSet<BindingId>,
        labeled: &LabeledSpans,
    ) -> Vec<LoanProblem> {
        let rules = (self.undivided).get_or_init(|| {
            let ties = UndividedTies::new(self.program);
            LoanRules::new(self.program, ties, SideBySideBorrows::new(self.program))
        });
        let facts = body.facts(BodyWalk::new(rules).keeping(kept.clone()));
        OutlivedBorrows::new(self.program, rules, body.definition()).problems(&facts, labeled)
    }
}
