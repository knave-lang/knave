use rustc_hash::FxHashSet;

use super::body_record::BodyRecord;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::losses::Losses;
use crate::core::BindingId;

pub struct LostLenders {
    lenders: FxHashSet<BindingId>,
}

impl LostLenders {
    pub fn among(record: &BodyRecord<'_>, losses: &Losses<'_>) -> Self {
        let mut lenders = FxHashSet::default();
        let mut found: Vec<BindingId> = (losses.unfollowed.iter())
            .chain(Self::given_to_lending_closures(record, losses))
            .flat_map(|held| Self::lenders_of(held, record))
            .collect();
        while let Some(lender) = found.pop() {
            if lenders.insert(lender) {
                found.extend(Self::lenders_of(
                    &Holdings::from(HeldValue::of(lender)),
                    record,
                ));
            }
        }
        Self { lenders }
    }

    pub fn is_empty(&self) -> bool {
        self.lenders.is_empty()
    }

    pub fn bindings(&self) -> &FxHashSet<BindingId> {
        &self.lenders
    }

    pub fn include(&self, lender: BindingId) -> bool {
        self.lenders.contains(&lender)
    }

    fn given_to_lending_closures<'b>(
        record: &'b BodyRecord<'_>,
        losses: &'b Losses<'_>,
    ) -> impl Iterator<Item = &'b Holdings> {
        (losses.given_to_closures.iter())
            .filter(|passed| !record.regions.of_holdings(&passed.closures).is_empty())
            .map(|passed| &passed.given)
    }

    fn lenders_of(held: &Holdings, record: &BodyRecord<'_>) -> impl Iterator<Item = BindingId> {
        (record.regions.of_holdings(held).into_iter())
            .filter_map(|loan| record.loans.lender_of(loan))
    }
}
