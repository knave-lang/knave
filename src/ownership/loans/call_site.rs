use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::lent_temporary_value::LentTemporaryValue;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use crate::types::{
    PositionTie, TemplateTies, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLambda,
};

pub struct CallSite<'c> {
    callee: &'c TypedExpr,
    arguments: &'c [TypedArgument],
    ties: Option<TemplateTies>,
    result_keeps_closures: bool,
    kept_arguments: Vec<usize>,
}

impl<'c> CallSite<'c> {
    pub fn new(
        callee: &'c TypedExpr,
        arguments: &'c [TypedArgument],
        rules: &LoanRules<'_>,
    ) -> Self {
        let result_keeps_closures =
            Self::result_of(callee).is_some_and(|result| rules.can_keep_a_closure(result));
        Self {
            callee,
            arguments,
            ties: rules.result_ties().of(callee),
            result_keeps_closures,
            kept_arguments: (rules.result_ties())
                .opaque_result_captures(callee, |ty| rules.can_keep_a_closure(ty)),
        }
    }

    fn result_of(callee: &TypedExpr) -> Option<&Type> {
        match &callee.ty {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }

    pub fn lent_temporary(
        &self,
        argument: &TypedArgument,
        rules: &LoanRules<'_>,
    ) -> Option<LentTemporaryValue> {
        if self.arguments.len() < 2 {
            return None;
        }
        let temporary = rules.temporary_lent_by(argument)?;
        let result = Self::result_of(self.callee).filter(|result| rules.holds_a_borrow(result))?;
        Some(LentTemporaryValue {
            built: temporary.span,
            borrower: self.callee.span,
            result_is_a_reference: result.is_reference(),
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

    pub fn result_holdings(&self, called: Holdings, passed: Vec<PassedHoldings>) -> Holdings {
        let held =
            passed
                .into_iter()
                .enumerate()
                .fold(Holdings::default(), |held, (position, passed)| {
                    match self.tie_at(position) {
                        Some(PositionTie::Lent) => held.merged(passed.all()),
                        Some(PositionTie::HeldBeneath) => held.merged(passed.held().referent()),
                        Some(PositionTie::Held) => held.merged(passed.all()),
                        None => held,
                    }
                });
        if self.result_keeps_closures {
            held.merged(called.narrowed(KeptCaptures::ResultCaptures))
        } else {
            held.narrowed(KeptCaptures::Nothing)
        }
    }

    fn tie_at(&self, position: usize) -> Option<PositionTie> {
        if self.kept_arguments.contains(&position) {
            return Some(PositionTie::Held);
        }
        self.ties.as_ref()?.tie_at(position)
    }
}

#[cfg(test)]
mod tests {
    use super::CallSite;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::loan_rules::LoanRules;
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
        let rules = LoanRules::of(source.program());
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
