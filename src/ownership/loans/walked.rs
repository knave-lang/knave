use super::crossed_layers::CrossedLayers;
use super::holdings::{Holdings, HoldingsMarker};
use super::item_owner::ItemOwner;
use super::lender::Lender;
use super::point_id::PointId;
use super::temporary_loan::TemporaryLoan;
use crate::types::TypedExpr;

pub struct Walked {
    pub end: PointId,
    pub held: Holdings,
}

impl Walked {
    pub fn at(end: PointId) -> Self {
        Self {
            end,
            held: Holdings::default(),
        }
    }

    pub fn holding(end: PointId, held: Holdings) -> Self {
        Self { end, held }
    }

    pub fn beneath(self, layers: usize) -> Self {
        Self {
            held: CrossedLayers::from(layers).dropped_from(self.held),
            ..self
        }
    }

    pub fn borrowed_from(self, owner: ItemOwner) -> Self {
        let held = HoldingsMarker::from(self.held).mark_borrowed_from(owner);
        Self::holding(self.end, held)
    }

    pub fn beside_a_loan_of<'w>(self, value: &'w TypedExpr, mut lender: Lender<'_, 'w>) -> Self {
        let lent = TemporaryLoan::of(value).held_by(&mut lender);
        Self::holding(self.end, self.held.merged(lent))
    }
}
