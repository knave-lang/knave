use rustc_hash::FxHashSet;

use super::finished_body::FinishedBody;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use crate::core::BindingId;

pub struct LostLenders {
    lenders: FxHashSet<BindingId>,
}

impl LostLenders {
    pub fn is_empty(&self) -> bool {
        self.lenders.is_empty()
    }

    pub fn include(&self, lender: BindingId) -> bool {
        self.lenders.contains(&lender)
    }
}

impl From<&FinishedBody<'_>> for LostLenders {
    fn from(body: &FinishedBody<'_>) -> Self {
        let mut lenders = FxHashSet::default();
        let mut found: Vec<BindingId> = (body.losses.unfollowed.iter())
            .flat_map(|held| body.lenders_of(held))
            .collect();
        while let Some(lender) = found.pop() {
            if lenders.insert(lender) {
                found.extend(body.lenders_of(&Holdings::from(HeldValue::of(lender))));
            }
        }
        Self { lenders }
    }
}
