use super::argument_move::ArgumentMove;
use super::callee_holdings::CalleeHoldings;
use super::held_value::HeldRole;
use super::holdings::{Holdings, OutermostLayer};
use super::kept_captures::KeptCaptures;
use super::lent_temporary_value::{LentTemporaryValue, TemporaryBorrower};
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use crate::ownership::kept_by_result::KeptByResult;
use crate::types::{
    PassedCall, PositionTie, TemplateTies, Type, TypedArgument, TypedExpr, TypedExprKind,
    TypedLambda,
};

pub struct CallSite<'c> {
    callee: &'c TypedExpr,
    arguments: &'c [TypedArgument],
    ties: Option<TemplateTies>,
    result_keeps_closures: bool,
    kept: KeptByResult,
}

impl<'c> CallSite<'c> {
    pub fn new(
        callee: &'c TypedExpr,
        arguments: &'c [TypedArgument],
        rules: &LoanRules<'_>,
    ) -> Self {
        let result_keeps_closures = Self::result_of(callee)
            .is_some_and(|result| rules.borrow_holding_types().can_keep_a_closure(result));
        Self {
            callee,
            arguments,
            ties: rules.ties().of(PassedCall { callee, arguments }),
            result_keeps_closures,
            kept: rules.ties().kept_by_the_result_of(callee),
        }
    }

    fn result_of(callee: &TypedExpr) -> Option<&Type> {
        match &callee.ty {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }

    pub fn lent_to_the_result(
        &self,
        temporary: &TypedExpr,
        rules: &LoanRules<'_>,
    ) -> Option<LentTemporaryValue> {
        let holding = rules.borrow_holding_types();
        let result = Self::result_of(self.callee)?;
        let call = self.callee.span;
        Some(LentTemporaryValue {
            built: temporary.span,
            borrower: if holding.include(temporary.ty.referent()) {
                TemporaryBorrower::Item(call)
            } else if result.is_reference() {
                TemporaryBorrower::Reference(call)
            } else {
                TemporaryBorrower::Holder(call)
            },
        })
    }

    pub fn repeated_lambda(&self) -> Option<&'c TypedLambda> {
        match &self.callee.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }

    pub fn callee(&self) -> &'c TypedExpr {
        self.callee
    }

    pub fn arguments(&self) -> &'c [TypedArgument] {
        self.arguments
    }

    pub fn parameter(&self, position: usize) -> Option<&'c Type> {
        match &self.callee.ty {
            Type::Function(_, parameters, _) => parameters.get(position),
            _ => None,
        }
    }

    pub fn result_holdings(
        &self,
        called: CalleeHoldings,
        passed: Vec<PassedHoldings>,
        moves: impl Fn(usize) -> ArgumentMove,
    ) -> Holdings {
        let traced = (self.kept.traced_closures().iter())
            .map(|closure| Holdings::from(HeldRole::CallResult.of(*closure)))
            .fold(Holdings::default(), Holdings::merged);
        let held = passed
            .into_iter()
            .enumerate()
            .fold(traced, |held, (position, passed)| {
                let Some(tie) = self.tie_at(position) else {
                    return held;
                };
                let passed = passed.moved(|| moves(position));
                match tie {
                    PositionTie::Lent => held.merged(Holdings::from(passed)),
                    PositionTie::LentOutermost => {
                        held.merged(Holdings::from(OutermostLayer(&Holdings::from(passed))))
                    }
                    PositionTie::HeldBeneath => held.merged(passed.beneath()),
                    PositionTie::Held => held.merged(Holdings::from(passed)),
                }
            });
        let held = if self.result_keeps_closures {
            held
        } else {
            held.narrowed(KeptCaptures::Nothing)
        };
        held.merged(self.kept_from_the_callee(called))
    }

    fn kept_from_the_callee(&self, called: CalleeHoldings) -> Holdings {
        match called {
            CalleeHoldings::Traced(held) | CalleeHoldings::Untraced(held)
                if self.result_keeps_closures =>
            {
                held.narrowed(KeptCaptures::ResultCaptures)
            }
            CalleeHoldings::Traced(held) => held.narrowed(KeptCaptures::Nothing),
            CalleeHoldings::Untraced(_) => Holdings::default(),
        }
    }

    fn tie_at(&self, position: usize) -> Option<PositionTie> {
        if self.kept.includes_argument(position) {
            return Some(PositionTie::Held);
        }
        self.ties.as_ref()?.tie_at(position)
    }
}

#[cfg(test)]
mod tests {
    use super::CallSite;
    use crate::ownership::every_borrow_kept::EveryBorrowKept;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::result_ties::ResultTies;
    use crate::types::{TypedExpr, TypedExprKind};

    struct SiteFixture;

    impl SiteFixture {
        fn with_site<T>(
            call: &TypedExpr,
            rules: &LoanRules<'_>,
            read: impl FnOnce(CallSite<'_>) -> T,
        ) -> T {
            match &call.kind {
                TypedExprKind::Call(callee, arguments) => {
                    read(CallSite::new(callee, arguments, rules))
                }
                _ => panic!("the value is a call"),
            }
        }
    }

    #[test]
    fn a_call_names_its_parameters_and_tells_a_repeated_lambda() {
        let source = LambdaSource::new(
            "(defn main ()\n  (local v (vec 1))\n  (local r (at v 0))\n  (local n (len v))\n  (println r n))",
        );
        let rules = LoanRules::new(
            source.program(),
            ResultTies::new(source.program()),
            EveryBorrowKept,
        );
        SiteFixture::with_site(source.bound("r"), &rules, |site| {
            assert!(
                site.parameter(0)
                    .is_some_and(|parameter| parameter.is_reference())
            );
            assert!(site.parameter(2).is_none());
            assert!(site.repeated_lambda().is_none());
        });
    }
}
