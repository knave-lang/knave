use std::cell::OnceCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::body_facts::BodyFacts;
use super::body_findings::BodyFindings;
use super::body_loans::BodyLoans;
use super::body_walk::BodyWalk;
use super::divided_values::DividedValues;
use super::kept::kept_names::KeptNames;
use super::kept::name_homes::NameHomes;
use super::kept_reads::KeptReads;
use super::labeled_spans::LabeledSpans;
use super::loan_findings::LoanFindings;
use super::loan_problems::LoanProblem;
use super::loan_rules::LoanRules;
use super::outlived::outlived_borrow_report::OutlivedBorrowReport;
use super::outlived::side_by_side_borrows::SideBySideBorrows;
use super::outlived::undivided_ties::UndividedTies;
use super::walks::checked_body::CheckedBody;
use crate::core::BindingId;
use crate::ownership::loans::type_variables::FilledVariables;
use crate::types::owners::{NameHome, PlainDrop};
use crate::types::{DefinitionTable, ProgramDefinitions, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    loans: BodyLoans<'p>,
    variables: Rc<FilledVariables<'p>>,
    undivided: OnceCell<LoanRules<'p>>,
    plain_drop: PlainDrop<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            loans: BodyLoans::new(program),
            variables: Rc::new(FilledVariables::new(program, DefinitionTable::of(program))),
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
        let facts = self.loans.facts(body.form());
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
            self.kept_arm_binders(body, &facts)
        } else {
            FxHashMap::default()
        };
        if !facts.outlived().loans().is_empty()
            || self.names_a_closure_of_one_lifetime(body)
            || self.lends_through_a_type_variable(body, &facts)
        {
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

    fn lends_through_a_type_variable(&self, body: &CheckedBody<'_>, facts: &BodyFacts<'_>) -> bool {
        facts.outlived().drop_a_lender() && self.variables.tie_an_argument_in(&body.form().steps())
    }

    fn kept_arm_binders(
        &self,
        body: &CheckedBody<'_>,
        facts: &BodyFacts<'_>,
    ) -> FxHashMap<BindingId, NameHome> {
        let kept_names = KeptNames::new(
            self.program,
            &self.plain_drop,
            self.loans.borrow_holding_types(),
        );
        let kept: FxHashSet<BindingId> = (facts.outlived().arm_binders().iter())
            .filter(|outlived| kept_names.admit(outlived))
            .map(|outlived| outlived.binding())
            .collect();
        if kept.is_empty() {
            return FxHashMap::default();
        }
        NameHomes::of((self.program, self.loans.drops()), &kept, body.form())
    }

    fn outlived_borrows(
        &self,
        body: &CheckedBody<'_>,
        kept: &FxHashMap<BindingId, NameHome>,
        labeled: &LabeledSpans,
    ) -> Vec<LoanProblem> {
        let rules = (self.undivided).get_or_init(|| {
            LoanRules::new(
                DividedValues::new(Rc::clone(self.loans.ties())),
                UndividedTies::new(Rc::clone(self.loans.ties()), Rc::clone(&self.variables)),
                KeptReads::new(self.program, SideBySideBorrows::new(self.program)),
            )
        });
        let walk = BodyWalk::new(rules).keeping(kept.clone());
        let facts = body.form().finished(walk).facts();
        OutlivedBorrowReport::new(self.program, rules, body.definition()).problems(&facts, labeled)
    }
}
