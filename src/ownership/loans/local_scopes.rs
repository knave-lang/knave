use super::body_flow::BodyFlow;
use super::holdings::Holdings;
use super::leaving_value::LeavingValue;
use super::left_arms::LeftArms;
use super::loan_id::LoanId;
use super::opaque_holder::OpaqueHolder;
use super::open_locals::OpenLocals;
use super::point_id::PointId;
use super::received_loan::ReceivedLoan;
use crate::core::BindingId;
use crate::types::TypedBinder;

pub struct LocalScopes<'b, 'w> {
    flow: &'b mut BodyFlow,
    open: &'b mut OpenLocals,
    arms: &'b mut LeftArms<'w>,
}

impl<'b, 'w> LocalScopes<'b, 'w> {
    pub fn new(
        flow: &'b mut BodyFlow,
        open: &'b mut OpenLocals,
        arms: &'b mut LeftArms<'w>,
    ) -> Self {
        Self { flow, open, arms }
    }

    pub fn arms(&mut self) -> &mut LeftArms<'w> {
        self.arms
    }

    pub fn define(&mut self, point: PointId, binder: &TypedBinder, held: &Holdings) {
        self.flow.graph.values().define(point, binder.binding);
        self.flow.regions.flow_into(binder.binding, held);
    }

    pub fn open(&mut self, holder: OpaqueHolder) {
        self.open.open(holder);
    }

    pub fn drop_holders_among(
        &mut self,
        owned: impl Iterator<Item = &'w TypedBinder> + Clone,
        at: PointId,
    ) -> PointId {
        let closed = self.open.closed_with(owned);
        self.drop_holders(&closed, at)
    }

    pub fn drop_every_holder(&mut self, at: PointId) -> PointId {
        let open = self.open.in_the_whole_body();
        self.drop_holders(&open, at)
    }

    fn drop_holders(&mut self, holders: &[OpaqueHolder], at: PointId) -> PointId {
        if holders.is_empty() {
            return at;
        }
        let end = self.flow.graph.join(&[at]);
        for holder in holders {
            self.flow.graph.values().drop_at(end, *holder);
        }
        end
    }

    pub fn end(
        &mut self,
        point: PointId,
        owned: impl IntoIterator<Item = BindingId>,
        value: &LeavingValue<'_>,
    ) {
        let used = self.loans_used_by(value);
        self.flow
            .graph
            .receive(point, used.into_iter().map(ReceivedLoan::Used));
        for binding in owned {
            self.flow.regions.end(binding);
        }
    }

    fn loans_used_by(&self, value: &LeavingValue<'_>) -> Vec<LoanId> {
        let regions = &self.flow.regions;
        match value {
            LeavingValue::Used(held) => regions.loans_of(held),
            LeavingValue::Dropped { held, hidden } => {
                let hidden = regions.loans_of(hidden);
                let mut loans = regions.loans_of(held);
                loans.retain(|loan| hidden.contains(loan));
                loans
            }
        }
    }
}
