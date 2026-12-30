use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_findings::BodyFindings;
use super::body_loans::BodyLoans;
use super::escaping_loans::EscapingLoans;
use super::kept_names::KeptNames;
use super::labeled_spans::LabeledSpans;
use super::loan_conflict::LoanConflict;
use super::loan_findings::LoanFindings;
use super::loan_problems::LoanProblem;
use crate::core::BindingId;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::owners::PlainDrop;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    loans: BodyLoans<'p>,
    plain_drop: PlainDrop<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            loans: BodyLoans::new(program),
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

    fn body_findings<'s>(
        &'s self,
        lambda: &'s TypedLambda,
        owner: ParameterOwner,
        labeled: &LabeledSpans,
    ) -> BodyFindings {
        let body = self.loans.checked(lambda);
        let facts = body.facts();
        let mut problems = self.problems(&body.conflicts(), labeled);
        let owned = OwnedValues::new(lambda, owner);
        problems.extend(EscapingLoans::new(facts, owned).problems(labeled));
        let findings = BodyFindings {
            problems,
            of_generic_results: self.problems(&body.conflicts_of_generic_results(), labeled),
            kept_arm_binders: self.kept_arm_binders(facts),
        };
        (facts.closures().iter())
            .map(|closure| self.body_findings(closure.lambda(), ParameterOwner::Closure, labeled))
            .fold(findings, BodyFindings::merged)
    }

    fn problems(&self, conflicts: &[LoanConflict<'_>], labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let mut pairs = FxHashSet::default();
        (conflicts.iter())
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| LoanProblem::conflict(conflict.diagnostic(&self.program.bindings)))
            .collect()
    }

    fn kept_arm_binders(&self, facts: &BodyFacts<'_>) -> FxHashSet<BindingId> {
        let kept_names = KeptNames::new(
            self.program,
            &self.plain_drop,
            self.loans.borrow_holding_types(),
        );
        (facts.outlived_arm_binders().iter())
            .filter(|outlived| kept_names.admit(outlived))
            .map(|outlived| outlived.binding())
            .collect()
    }
}
