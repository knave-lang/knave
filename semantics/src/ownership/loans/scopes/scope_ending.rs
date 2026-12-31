use super::temporaries::lasting_temporary::LastingTemporary;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;
use crate::types::TypedBinder;

pub struct ScopeEnding<'w> {
    pub point: PointId,
    pub dropped: DroppedStorage<'w>,
    pub carried: Holdings,
}

#[derive(Clone, Default)]
pub struct DroppedStorage<'w> {
    pub locals: Vec<&'w TypedBinder>,
    pub temporaries: Vec<HeldTemporary<'w>>,
}

#[derive(Clone, Copy)]
pub struct HeldTemporary<'w> {
    pub temporary: LastingTemporary<'w>,
    pub loan: LoanId,
}

impl DroppedStorage<'_> {
    pub fn is_empty(&self) -> bool {
        self.locals.is_empty() && self.temporaries.is_empty()
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.locals.extend(other.locals);
        self.temporaries.extend(other.temporaries);
        self
    }
}
