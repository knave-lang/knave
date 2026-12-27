use rustc_hash::FxHashMap;

use super::finished_body::FinishedBody;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_kind::LoanKind;
use super::lost_lenders::LostLenders;
use super::lost_slots::LostSlots;
use super::lost_values::LostValues;
use super::point_id::PointId;
use crate::core::BindingId;
use crate::ownership::loan_slots::Slot;

pub struct UndividedBody<'w> {
    body: FinishedBody<'w>,
    lost: LostLenders,
}

impl<'w> UndividedBody<'w> {
    pub fn new(body: FinishedBody<'w>, lost: LostLenders) -> Self {
        Self { body, lost }
    }

    pub fn restore_loans_of<'b>(&self, mut body: FinishedBody<'b>) -> FinishedBody<'b> {
        let lost = LostValues::within(&body.regions, self.lost_in(&body));
        body.restored = (lost.bindings())
            .flat_map(|binding| self.held_by(binding).map(move |loan| (binding, loan)))
            .collect();
        if lost.reach(&body.returned) {
            let returned = self.held_anywhere(&self.body.returned);
            body.returned = body.returned.merged(returned);
        }
        for (point, _) in &body.losses.received {
            let received = self.received_at(*point);
            (body.graph).receive(*point, received.loans().map(|(_, loan)| loan));
        }
        body
    }

    fn held_by(&self, binding: BindingId) -> impl Iterator<Item = LoanId> + '_ {
        let held = Holdings::from(HeldValue::of(binding));
        self.lost_loans_of(&held)
    }

    fn lost_in(&self, body: &FinishedBody<'_>) -> FxHashMap<BindingId, LostSlots> {
        let mut lost = body.losses.defined.clone();
        for root in Self::roots_stored_into(body).chain(Self::roots_stored_into(&self.body)) {
            lost.insert(root, LostSlots::everywhere());
        }
        lost
    }

    fn roots_stored_into<'b>(body: &'b FinishedBody<'_>) -> impl Iterator<Item = BindingId> + 'b {
        let targets = body.losses.stored_into.iter();
        targets
            .flat_map(|target| body.regions.of_holdings(target))
            .map(|loan| body.loans.loan(loan).lending())
            .filter(|lending| AsRef::<dyn LoanKind>::as_ref(lending).is_exclusive())
            .map(|lending| lending.lent().root())
    }

    fn received_at(&self, point: PointId) -> Holdings {
        (self.body.losses.received.iter())
            .filter(|(received, _)| *received == point)
            .map(|(_, passed)| self.held_anywhere(passed))
            .fold(Holdings::default(), Holdings::merged)
    }

    fn held_anywhere(&self, held: &Holdings) -> Holdings {
        (self.lost_loans_of(held))
            .map(|loan| Holdings::from((Slot::ANYWHERE, loan)))
            .fold(Holdings::default(), Holdings::merged)
    }

    fn lost_loans_of(&self, held: &Holdings) -> impl Iterator<Item = LoanId> + use<'_, 'w> {
        (self.body.regions.of_holdings(held).into_iter())
            .filter(|loan| self.lost.include(self.body.loans.lender_of(*loan)))
    }
}
