use std::cell::OnceCell;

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
use super::outlived_borrows::OutlivedBorrows;
use super::side_by_side_borrows::SideBySideBorrows;
use super::undivided_ties::UndividedTies;
use crate::core::BindingId;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::result_ties::ResultTies;
use crate::types::owners::PlainDrop;
use crate::types::{ProgramDefinitions, TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
    undivided: OnceCell<LoanRules<'p>>,
    plain_drop: PlainDrop<'p>,
}

struct CheckedBody<'p> {
    definition: &'p TypedDefinition,
    lambda: &'p TypedLambda,
    owner: ParameterOwner,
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
        self.user_functions()
            .map(|(definition, lambda)| {
                let body = CheckedBody {
                    definition,
                    lambda,
                    owner: ParameterOwner::Function,
                };
                self.body_findings(&body, labeled)
            })
            .fold(BodyFindings::default(), BodyFindings::merged)
            .into()
    }

    fn user_functions(&self) -> impl Iterator<Item = (&'p TypedDefinition, &'p TypedLambda)> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((definition, lambda.as_ref())),
                _ => None,
            })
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
        let owned = OwnedValues::new(body.lambda, body.owner);
        problems.extend(EscapingLoans::new(&facts, owned).problems(labeled));
        let kept_arm_binders = self.kept_arm_binders(&facts);
        if !facts.outlived_loans().is_empty() {
            problems.extend(self.outlived_borrows(body, &kept_arm_binders, labeled));
        }
        let findings = BodyFindings {
            problems,
            kept_arm_binders,
        };
        (facts.closures().iter())
            .map(|closure| {
                let inner = CheckedBody {
                    lambda: closure.lambda(),
                    owner: ParameterOwner::Closure,
                    ..*body
                };
                self.body_findings(&inner, labeled)
            })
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
        OutlivedBorrows::new(self.program, rules, &body.definition.value).problems(&facts, labeled)
    }
}

impl<'p> CheckedBody<'p> {
    fn facts<'w>(&self, walk: BodyWalk<'w>) -> BodyFacts<'w>
    where
        'p: 'w,
    {
        match self.owner {
            ParameterOwner::Function => walk.walk_function(self.definition, self.lambda),
            ParameterOwner::Closure | ParameterOwner::Loop => walk.walk(self.lambda),
        }
    }
}
