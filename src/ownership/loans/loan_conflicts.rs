use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_findings::BodyFindings;
use super::body_walk::BodyWalk;
use super::escaping_loans::EscapingLoans;
use super::kept_names::KeptNames;
use super::labeled_spans::LabeledSpans;
use super::loan_findings::LoanFindings;
use super::loan_problems::LoanProblem;
use super::loan_rules::LoanRules;
use crate::core::BindingId;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::result_ties::ResultTies;
use crate::types::owners::PlainDrop;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
    plain_drop: PlainDrop<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::new(program, ResultTies::new(program), EveryBorrowKept),
            plain_drop: PlainDrop::new(program),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanFindings {
        self.user_functions()
            .map(|lambda| self.body_findings(lambda, ParameterOwner::Function, labeled))
            .fold(BodyFindings::default(), BodyFindings::merged)
            .into()
    }

    fn user_functions(&self) -> impl Iterator<Item = &'p TypedLambda> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
    }

    fn body_findings(
        &self,
        lambda: &'p TypedLambda,
        owner: ParameterOwner,
        labeled: &LabeledSpans,
    ) -> BodyFindings {
        let facts = BodyWalk::new(&self.rules).walk(lambda);
        let mut pairs = FxHashSet::default();
        let mut problems: Vec<LoanProblem> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| LoanProblem::conflict(conflict.diagnostic(&self.program.bindings)))
            .collect();
        let owned = OwnedValues::new(lambda, owner);
        problems.extend(EscapingLoans::new(&facts, owned).problems(labeled));
        let findings = BodyFindings {
            problems,
            kept_arm_binders: self.kept_arm_binders(&facts),
        };
        (facts.closures().iter())
            .map(|closure| self.body_findings(closure.lambda(), ParameterOwner::Closure, labeled))
            .fold(findings, BodyFindings::merged)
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
}
