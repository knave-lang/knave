use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
use crate::types::{
    PositionTie, TemplateTies, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLambda,
};

pub struct CallSite<'c> {
    callee: &'c TypedExpr,
    arguments: &'c [TypedArgument],
    ties: Option<TemplateTies>,
    result_keeps_closures: bool,
    kept_arguments: Vec<usize>,
    rules: &'c LoanRules<'c>,
}

impl<'c> CallSite<'c> {
    pub fn new(
        callee: &'c TypedExpr,
        arguments: &'c [TypedArgument],
        rules: &'c LoanRules<'c>,
    ) -> Self {
        let result_keeps_closures =
            Self::result_of(callee).is_some_and(|result| rules.can_keep_a_closure(result));
        Self {
            callee,
            arguments,
            ties: rules.result_ties().of(callee),
            result_keeps_closures,
            kept_arguments: rules
                .result_ties()
                .opaque_result_captures(callee, |ty| rules.can_keep_a_closure(ty)),
            rules,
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

    pub fn result_holdings(&self, called: Holdings, passed: Vec<PassedHoldings>) -> Holdings {
        let held = passed
            .iter()
            .enumerate()
            .filter_map(|(position, passed)| self.kept_by_result(position, passed))
            .fold(Holdings::default(), Holdings::merged);
        if self.result_keeps_closures {
            let captured = called.narrowed(KeptCaptures::ResultCaptures);
            held.merged(captured.moved(&SlotLinks::everywhere()))
        } else {
            held.narrowed(KeptCaptures::Nothing)
        }
    }

    fn kept_by_result(&self, position: usize, passed: &PassedHoldings) -> Option<Holdings> {
        let held = match self.tie_at(position)? {
            PositionTie::HeldBeneath => passed.held().moved(&SlotMove::BENEATH_THE_TOP.into()),
            PositionTie::Lent | PositionTie::Held => passed.all(),
        };
        if held.is_empty() {
            return None;
        }
        let links = self.rules.result_ties().links(self.callee, position);
        Some(held.moved(&links))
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
        fn with_site<'c, T>(
            call: &'c TypedExpr,
            rules: &'c LoanRules<'c>,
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
