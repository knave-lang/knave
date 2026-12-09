use super::holdings::Holdings;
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
}

impl<'c> CallSite<'c> {
    pub fn new(
        callee: &'c TypedExpr,
        arguments: &'c [TypedArgument],
        rules: &LoanRules<'_>,
    ) -> Self {
        Self {
            callee,
            arguments,
            ties: rules.ties(callee),
            result_keeps_closures: Self::result_of(callee)
                .is_some_and(|result| rules.can_keep_a_closure(result)),
        }
    }

    fn result_of(callee: &TypedExpr) -> Option<&Type> {
        match &callee.ty {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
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

    pub fn result_holdings(&self, passed: Vec<PassedHoldings>) -> Holdings {
        let Some(ties) = &self.ties else {
            return Holdings::default();
        };
        passed
            .into_iter()
            .enumerate()
            .filter(|(position, _)| !self.drops_the_closure_at(*position))
            .fold(Holdings::default(), |held, (position, passed)| {
                match ties.tie_at(position) {
                    Some(PositionTie::Lent) => held.merged(passed.all()),
                    Some(PositionTie::HeldBeneath) => held.merged(passed.held().referent()),
                    Some(PositionTie::Held) => held.merged(passed.all()),
                    None => held,
                }
            })
    }

    fn drops_the_closure_at(&self, position: usize) -> bool {
        let passes_a_closure = matches!(self.parameter(position), Some(Type::Function(..)));
        passes_a_closure && !self.result_keeps_closures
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
