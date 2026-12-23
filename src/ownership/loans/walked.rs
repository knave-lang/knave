use super::holdings::Holdings;
use super::loan_depth::LoanDepth;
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
        if owner.ty.is_reference() {
            Self::holding(self.end, self.held.referent())
        } else {
            self
        }
    }

    pub fn held_at_every_layer(self) -> Self {
        let deepest = (0..LoanDepth::LAYERS).fold(self.held.clone(), |held, _| held.within());
        Self::holding(self.end, self.held.merged(deepest))
    }
}
