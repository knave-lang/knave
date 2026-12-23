use super::holdings::Holdings;
use super::lender::Lender;
use super::point_id::PointId;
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

    pub fn copied_out_of(self, owner: &TypedExpr) -> Self {
        let held =
            (0..owner.ty.depth_of_references_and_muts()).fold(self.held, |held, _| held.referent());
        Self::holding(self.end, held)
    }

    pub fn lent_as_temporary<'w>(self, value: &'w TypedExpr, mut lender: Lender<'_, 'w>) -> Self {
        let lent = lender.lend_temporary(value);
        Self::holding(self.end, self.held.within().merged(lent))
    }
}
