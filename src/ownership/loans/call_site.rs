use std::rc::Rc;

use super::held_value::HeldRole;
use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::loan_rules::LoanRules;
use super::lost_slots::LostSlots;
use super::passed_flows::PassedFlows;
use super::passed_holdings::PassedHoldings;
use super::sibling_holdings::SiblingHoldings;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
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
    rules: &'c LoanRules<'c>,
}

impl<'c> CallSite<'c> {
    pub fn new(
        callee: &'c TypedExpr,
        arguments: &'c [TypedArgument],
        rules: &'c LoanRules<'c>,
    ) -> Self {
        let result_keeps_closures = Self::result_of(callee)
            .is_some_and(|result| rules.borrow_holding_types().can_keep_a_closure(result));
        Self {
            callee,
            arguments,
            ties: rules.ties().of(PassedCall { callee, arguments }),
            result_keeps_closures,
            kept: rules.ties().kept_by_the_result_of(callee),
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
        PassedCall {
            callee: self.callee,
            arguments: self.arguments,
        }
        .parameter(position)
    }

    pub fn result_holdings(
        &self,
        (called, passed): (Holdings, Vec<PassedHoldings>),
        flows: Option<&PassedFlows<'_>>,
    ) -> Holdings {
        let traced = (self.kept.traced_closures().iter())
            .map(|closure| Holdings::from(HeldRole::CallResult.of(*closure)))
            .fold(Holdings::default(), Holdings::merged);
        let lost = self.lost_by_the_call(&called, &passed);
        let held = passed
            .into_iter()
            .enumerate()
            .filter_map(|(position, passed)| {
                let held = self.held_by_result(position, passed)?;
                Some(held.moved(&self.links(position, flows)))
            })
            .fold(traced.merged(lost), SiblingHoldings::merged);
        if self.result_keeps_closures {
            let captured = called.narrowed(KeptCaptures::ResultCaptures);
            held.merged(captured.moved(&SlotLinks::everywhere()))
        } else {
            held.narrowed(KeptCaptures::Nothing)
        }
    }

    fn lost_by_the_call(&self, called: &Holdings, passed: &[PassedHoldings]) -> Holdings {
        let is_followed = self.ties.is_some();
        if is_followed || (called.is_empty() && passed.iter().all(PassedHoldings::is_empty)) {
            Holdings::default()
        } else {
            Holdings::from(LostSlots::everywhere())
        }
    }

    fn held_by_result(&self, position: usize, passed: PassedHoldings) -> Option<Holdings> {
        let held = match self.tie_at(position)? {
            PositionTie::HeldBeneath => passed.beneath(),
            PositionTie::LentOutermost => passed.all().moved(&SlotMove::TOP_ONLY.into()),
            PositionTie::Lent | PositionTie::Held => passed.all(),
        };
        (!held.is_empty()).then_some(held)
    }

    fn links(&self, position: usize, flows: Option<&PassedFlows<'_>>) -> Rc<SlotLinks> {
        match flows {
            Some(flows) => Rc::new(flows.links(position)),
            None => self.rules.ties().links(self.callee, position),
        }
    }

    pub fn tied_call(&self) -> Option<PassedCall<'c>> {
        self.ties.as_ref()?;
        Some(PassedCall {
            callee: self.callee,
            arguments: self.arguments,
        })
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
