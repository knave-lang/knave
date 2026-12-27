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

    fn given_to_lending_closures<'b>(
        body: &'b FinishedBody<'_>,
    ) -> impl Iterator<Item = &'b Holdings> {
        (body.losses.given_to_closures.iter())
            .filter(|passed| !body.regions.of_holdings(&passed.closures).is_empty())
            .map(|passed| &passed.given)
    }

    pub fn include(&self, lender: BindingId) -> bool {
        self.lenders.contains(&lender)
    }
}

impl From<&FinishedBody<'_>> for LostLenders {
    fn from(body: &FinishedBody<'_>) -> Self {
        let mut lenders = FxHashSet::default();
        let mut found: Vec<BindingId> = (body.losses.unfollowed.iter())
            .chain(Self::given_to_lending_closures(body))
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
