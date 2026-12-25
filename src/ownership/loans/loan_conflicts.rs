use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::closure::Closure;
use super::escaping_loans::EscapingLoans;
use super::keeper::Keeper;
use super::kept_loan::{KeptBorrow, KeptLoan};
use super::labeled_spans::LabeledSpans;
use super::lent_local::LentLocal;
use super::loan_reports::{DroppedValueReport, LoanReports};
use super::loan_rules::LoanRules;
use super::over_borrowed_reads::OverBorrowedReads;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::outlived_value_problems::OutlivedValueProblems;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

#[derive(Clone, Copy)]
struct CheckedBody<'p> {
    name: Option<BindingId>,
    function: &'p TypedLambda,
    lambda: &'p TypedLambda,
    owner: ParameterOwner,
    is_named_closure: bool,
}

impl<'p> CheckedBody<'p> {
    fn of_function(name: BindingId, lambda: &'p TypedLambda) -> Self {
        Self {
            name: Some(name),
            function: lambda,
            lambda,
            owner: ParameterOwner::Function,
            is_named_closure: false,
        }
    }

    fn closure(self, closure: &Closure<'p>) -> Self {
        Self {
            name: None,
            function: self.function,
            lambda: closure.lambda(),
            owner: ParameterOwner::Closure,
            is_named_closure: closure.is_named(),
        }
    }

    fn facts<'w>(self, rules: &'w LoanRules<'w>) -> BodyFacts<'w>
    where
        'p: 'w,
    {
        let walk = BodyWalk::new(rules);
        match self.name {
            Some(name) => walk.walk_function(name, self.lambda),
            None => walk.walk(self.lambda),
        }
    }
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
            .map(|(name, lambda)| {
                self.body_reports(CheckedBody::of_function(name, lambda), labeled)
            })
            .fold(LoanReports::default(), LoanReports::merged)
            .reported_once()
    }

    fn user_functions(&self) -> impl Iterator<Item = (BindingId, &'p TypedLambda)> + '_ {
        self.program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((definition.binding, lambda.as_ref())),
                _ => None,
            })
    }

    fn body_reports(&self, body: CheckedBody<'p>, labeled: &LabeledSpans) -> LoanReports {
        let facts = body.facts(&self.rules);
        let mut pairs = FxHashSet::default();
        let mut conflicts: Vec<Diagnostic> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| conflict.diagnostic(&self.program.bindings))
            .collect();
        let owned = OwnedValues::new(body.lambda, body.owner);
        conflicts.extend(self.escaping(&facts, body, labeled));
        let reports = LoanReports {
            conflicts,
            dropped_values: self.dropped_values(&facts, owned),
            field_passers: (facts.passes_a_field())
                .then(|| LambdaAddress::of(body.function))
                .into_iter()
                .collect(),
        };
        let reports = reports.merged(self.kept_arguments(&facts, body));
        (facts.closures().iter())
            .map(|closure| self.body_reports(body.closure(closure), labeled))
            .fold(reports, LoanReports::merged)
    }

    fn escaping(
        &self,
        facts: &BodyFacts<'_>,
        body: CheckedBody<'p>,
        labeled: &LabeledSpans,
    ) -> Vec<Diagnostic> {
        let owned = OwnedValues::new(body.lambda, body.owner);
        if OverBorrowedReads::may_reach_the_result_of(body.lambda) {
            let over_borrowed = OverBorrowedReads::new(self.program);
            let ties = ResultTies::new(self.program);
            let rules = LoanRules::new(self.program, ties, over_borrowed);
            let joined = body.facts(&rules);
            EscapingLoans::new(&joined, owned).diagnostics(labeled)
        } else {
            EscapingLoans::new(facts, owned).diagnostics(labeled)
        }
    }

    fn kept_arguments(&self, facts: &BodyFacts<'_>, body: CheckedBody<'p>) -> LoanReports {
        if !body.is_named_closure {
            return LoanReports::default();
        }
        let problems = OutlivedValueProblems::new(&self.program.bindings);
        let kept = facts.outliving().arguments_stored_outside(body.lambda);
        LoanReports {
            dropped_values: (kept.iter())
                .map(|kept| DroppedValueReport::from(problems.kept(kept)))
                .collect(),
            ..LoanReports::default()
        }
    }

    fn dropped_values(
        &self,
        facts: &BodyFacts<'_>,
        owned: OwnedValues<'_>,
    ) -> Vec<DroppedValueReport> {
        let problems = OutlivedValueProblems::new(&self.program.bindings);
        let outliving = facts.outliving();
        let returned = outliving.returned_temporaries().into_iter();
        let kept = outliving.kept_loans().into_iter();
        let stored = (outliving.places_stored_outside().into_iter()).filter_map(|stored| {
            let owner = owned.binder(stored.place.root())?;
            let lent = LentLocal::of(owner, &self.rules);
            (lent.drops_what_it_lends(stored.place.place())).then_some(KeptLoan {
                lent: KeptBorrow::Local {
                    place: stored.place,
                    owner: owner.span,
                    built_at: None,
                },
                keeper: Keeper::Value(stored.target),
            })
        });
        (returned.map(|temporary| DroppedValueReport::from(problems.returned(temporary))))
            .chain(kept.chain(stored).map(|kept| DroppedValueReport {
                diagnostic: problems.kept(&kept),
                built_at: kept.built_at(),
            }))
            .collect()
    }
}
