use std::rc::Rc;

use super::awaiting::AwaitedHoldings;
use super::held_value::HeldRole;
use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::loan_rules::LoanRules;
use super::passed_flows::PassedFlows;
use super::passed_holdings::PassedHoldings;
use crate::ownership::emitted_signatures::KeptByResult;
use crate::ownership::emitted_signatures::KeptPart;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
use crate::types::{PassedCall, PositionTie, TemplateTies};

pub struct CallResult<'c> {
    call: PassedCall<'c>,
    ties: Option<TemplateTies>,
    keeps_closures: bool,
    kept: KeptByResult,
    rules: &'c LoanRules<'c>,
}

impl<'c> CallResult<'c> {
    pub fn of(call: PassedCall<'c>, rules: &'c LoanRules<'c>) -> Self {
        let keeps_closures = (call.callee.ty.function_result())
            .is_some_and(|result| rules.borrow_holding_types().can_keep_a_closure(result));
        Self {
            call,
            ties: rules.ties().of(call),
            keeps_closures,
            kept: rules.ties().kept_by_the_result_of(call.callee),
            rules,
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

    pub fn kept_until_the_call(
        &self,
        passed: &[PassedHoldings],
        flows: Option<&PassedFlows<'_>>,
    ) -> AwaitedHoldings {
        (passed.iter().enumerate())
            .filter(|(position, passed)| !passed.is_empty() && self.tie_at(*position).is_none())
            .filter_map(|(position, passed)| {
                let links = self.links_until_the_call(position, flows)?;
                let received = passed.received();
                let received = received.awaited().joined_with(received.known());
                Some(AwaitedHoldings::from(received.moved(&links)))
            })
            .fold(AwaitedHoldings::default(), AwaitedHoldings::merged)
    }

    fn links_until_the_call(
        &self,
        position: usize,
        flows: Option<&PassedFlows<'_>>,
    ) -> Option<Rc<SlotLinks>> {
        let kept = self.rules.ties().kept_until_the_call(self.call, position)?;
        Some(match (kept, flows) {
            (KeptPart::Whole, _) => Rc::new(SlotLinks::everywhere()),
            (KeptPart::NamedBy(_), Some(flows)) => Rc::new(flows.links(position)),
            (KeptPart::NamedBy(callee), None) => self.rules.values().call_links(callee, position),
        })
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
            && !self.rules.ties().leave_out(self.call.callee, position)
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
            None => self.rules.values().call_links(self.call.callee, position),
        }
    }

    fn tie_at(&self, position: usize) -> Option<PositionTie> {
        if self.kept.includes_argument(position) {
            return Some(PositionTie::Held);
        }
        self.ties.as_ref()?.tie_at(position)
    }
}
