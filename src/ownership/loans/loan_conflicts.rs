use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::{LoanProblem, LoanProblems};
use super::loan_rules::LoanRules;
use super::outlived_borrows::OutlivedBorrows;
use super::side_by_side_borrows::SideBySideBorrows;
use super::undivided_ties::UndividedTies;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::result_ties::ResultTies;
use crate::types::{ProgramDefinitions, TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
    undivided: OnceCell<LoanRules<'p>>,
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
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanProblems {
        LoanProblems::one_per_place(self.user_functions().flat_map(|(definition, lambda)| {
            let body = CheckedBody {
                definition,
                lambda,
                owner: ParameterOwner::Function,
            };
            self.body_problems(&body, labeled)
        }))
    }

    fn user_functions(&self) -> impl Iterator<Item = (&'p TypedDefinition, &'p TypedLambda)> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((definition, lambda.as_ref())),
                _ => None,
            })
    }

    fn body_problems(&self, body: &CheckedBody<'_>, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let facts = body.facts(&self.rules);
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
        if !facts.outlived_loans().is_empty() {
            problems.extend(self.outlived_borrows(body, labeled));
        }
        for closure in facts.closures() {
            let inner = CheckedBody {
                lambda: closure.lambda(),
                owner: ParameterOwner::Closure,
                ..*body
            };
            problems.extend(self.body_problems(&inner, labeled));
        }
        problems
    }

    fn outlived_borrows(&self, body: &CheckedBody<'_>, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let rules = (self.undivided).get_or_init(|| {
            let ties = UndividedTies::new(self.program);
            LoanRules::new(self.program, ties, SideBySideBorrows::new(self.program))
        });
        OutlivedBorrows::new(self.program, rules, &body.definition.value)
            .problems(&body.facts(rules), labeled)
    }
}

impl<'p> CheckedBody<'p> {
    fn facts<'w>(&self, rules: &'w LoanRules<'w>) -> BodyFacts<'w>
    where
        'p: 'w,
    {
        let walk = BodyWalk::new(rules);
        match self.owner {
            ParameterOwner::Function => walk.walk_function(self.definition, self.lambda),
            ParameterOwner::Closure | ParameterOwner::Loop => walk.walk(self.lambda),
        }
    }
}
