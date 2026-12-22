use super::holdings::{Holdings, LazyItems};
use super::item_reads::ItemReads;
use super::kept_captures::KeptCaptures;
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
            ties: rules.ties(callee),
            result_keeps_closures,
            kept_arguments: rules.opaque_result_captures(callee),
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

    pub fn item_callbacks(&self) -> impl Iterator<Item = &'c TypedExpr> + '_ {
        let reads_items = (0..self.arguments.len())
            .any(|position| self.tie_at(position) == Some(PositionTie::HeldThroughCallbacks));
        self.arguments
            .iter()
            .map(|argument| &argument.value)
            .filter(move |value| reads_items && matches!(value.ty, Type::Function(..)))
    }

    pub fn result_holdings(
        &self,
        called: Holdings,
        passed: Vec<PassedHoldings>,
        items: &ItemReads,
    ) -> Holdings {
        let held =
            passed
                .into_iter()
                .enumerate()
                .fold(Holdings::default(), |held, (position, passed)| {
                    match self.tie_at(position) {
                        Some(PositionTie::Lent) => held.merged(passed.all()),
                        Some(PositionTie::HeldBeneath) => held.merged(passed.held().referent()),
                        Some(PositionTie::Held) => held.merged(passed.all()),
                        Some(PositionTie::HeldThroughCallbacks) => {
                            let source = passed.all();
                            let items = items.of(&source);
                            held.merged(Holdings::from(LazyItems { source, items }))
                        }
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
        let tie = self.ties.as_ref().and_then(|ties| ties.tie_at(position));
        if self.kept_arguments.contains(&position) && tie != Some(PositionTie::HeldThroughCallbacks)
        {
            return Some(PositionTie::Held);
        }
        tie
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
