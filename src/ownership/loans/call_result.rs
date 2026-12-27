use std::rc::Rc;

use super::held_value::HeldRole;
use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::loan_rules::LoanRules;
use super::passed_flows::PassedFlows;
use super::passed_holdings::PassedHoldings;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
use crate::types::{PassedCall, PositionTie, TemplateTies, Type, TypedExpr};

pub struct CallResult<'c> {
    call: PassedCall<'c>,
    ties: Option<TemplateTies>,
    keeps_closures: bool,
    kept: KeptByResult,
    rules: &'c LoanRules<'c>,
}

impl<'c> CallResult<'c> {
    pub fn of(call: PassedCall<'c>, rules: &'c LoanRules<'c>) -> Self {
        let keeps_closures = Self::type_given_by(call.callee)
            .is_some_and(|result| rules.borrow_holding_types().can_keep_a_closure(result));
        Self {
            call,
            ties: rules.ties().of(call),
            keeps_closures,
            kept: rules.ties().kept_by_the_result_of(call.callee),
            rules,
        }
    }

    fn type_given_by(callee: &TypedExpr) -> Option<&Type> {
        match &callee.ty {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }

    pub fn tied_call(&self) -> Option<PassedCall<'c>> {
        self.ties.as_ref().map(|_| self.call)
    }

    pub fn holdings(
        &self,
        (called, passed): (Holdings, Vec<PassedHoldings>),
        flows: Option<&PassedFlows<'_>>,
    ) -> Holdings {
        let traced = (self.kept.traced_closures().iter())
            .map(|closure| Holdings::from(HeldRole::CallResult.of(*closure)))
            .fold(Holdings::default(), Holdings::merged);
        let held = passed
            .into_iter()
            .enumerate()
            .filter_map(|(position, passed)| {
                let held = self.held_by_result(position, passed)?;
                Some(held.moved(&self.links(position, flows)))
            })
            .fold(traced, Holdings::merged);
        if self.keeps_closures {
            let captured = called.narrowed(KeptCaptures::ResultCaptures);
            held.merged(captured.moved(&SlotLinks::everywhere()))
        } else {
            held.narrowed(KeptCaptures::Nothing)
        }
    }

    pub fn unfollowed(
        &self,
        called: &Holdings,
        passed: &[PassedHoldings],
        flows: Option<&PassedFlows<'_>>,
    ) -> Holdings {
        let captured = Some(called).filter(|_| !self.keeps_closures).cloned();
        (passed.iter().enumerate())
            .filter(|(position, passed)| !passed.is_empty() && self.may_lose(*position, flows))
            .map(|(_, passed)| passed.received().into_owned())
            .fold(captured.unwrap_or_default(), Holdings::merged)
    }

    fn may_lose(&self, position: usize, flows: Option<&PassedFlows<'_>>) -> bool {
        self.tie_at(position).is_none()
            && !flows.is_some_and(|flows| flows.show(position))
            && (self.ties.is_none()
                || !(self.rules.ties().links(self.call.callee, position)).is_empty())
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
            None => self.rules.ties().links(self.call.callee, position),
        }
    }

    fn tie_at(&self, position: usize) -> Option<PositionTie> {
        if self.kept.includes_argument(position) {
            return Some(PositionTie::Held);
        }
        self.ties.as_ref()?.tie_at(position)
    }
}
