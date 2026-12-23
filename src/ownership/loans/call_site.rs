use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::returned_from::{ResultHolder, ReturnedFrom, UnnamedLoans};
use super::returned_holdings::ReturnedHoldings;
use crate::types::{
    PositionTie, TemplateTies, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLambda,
};

pub struct CallSite<'c> {
    rules: &'c LoanRules<'c>,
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
        rules: &'c LoanRules<'c>,
    ) -> Self {
        let result_keeps_closures = Self::result_of(callee)
            .is_some_and(|result| rules.pipelines().may_hold_a_closure(result));
        Self {
            rules,
            callee,
            arguments,
            ties: rules.result_ties().of(callee),
            result_keeps_closures,
            kept_arguments: rules
                .result_ties()
                .opaque_result_captures(callee, |ty| rules.pipelines().may_hold_a_closure(ty)),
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
        mut returned: ReturnedHoldings<'_, 'c>,
    ) -> Holdings {
        let held = passed
            .into_iter()
            .enumerate()
            .filter_map(|(position, passed)| {
                let tie = self.tie_at(position)?;
                let lent = if passed.is_empty() {
                    None
                } else {
                    self.returned_from(position)
                };
                Some(returned.through(tie, passed, lent))
            })
            .fold(Holdings::default(), Holdings::merged);
        if self.result_keeps_closures {
            held.merged(called.narrowed(KeptCaptures::ResultCaptures))
        } else {
            held.narrowed(KeptCaptures::Nothing)
        }
    }

    fn returned_from(&self, position: usize) -> Option<ReturnedFrom<'c>> {
        let holder = self.result_holder();
        if holder != ResultHolder::Iterator && self.kept_arguments.contains(&position) {
            return None;
        }
        let Type::Function(_, parameters, result) =
            self.rules.result_ties().signature(self.callee)?
        else {
            return None;
        };
        Some(ReturnedFrom {
            parameters,
            parameter: parameters.get(position)?,
            argument: self.parameter(position)?,
            result,
            unnamed: UnnamedLoans::Kept,
            holder,
        })
    }

    fn result_holder(&self) -> ResultHolder {
        let returns_an_iterator = Self::result_of(self.callee)
            .is_some_and(|result| self.rules.pipelines().holds_an_iterator(result));
        if returns_an_iterator {
            ResultHolder::Iterator
        } else {
            ResultHolder::Value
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
