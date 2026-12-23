use std::collections::BTreeSet;

use super::body_facts::BodyFacts;
use super::followed_calls::FollowedCalls;
use super::holdings::{Holdings, LentByPlaces};
use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use super::recorded_loan::RecordedLoan;

#[derive(Default)]
pub struct ItemReads {
    offsets: BTreeSet<isize>,
    any_of_a_place: bool,
}

impl ItemReads {
    const PROBE_LAYERS: usize = 7;

    pub fn probing(probe: LoanId) -> Holdings {
        (0..Self::PROBE_LAYERS).fold(Holdings::from(probe), |held, _| held.within())
    }

    pub fn of_probe(callback: &BodyFacts<'_>, calls: &FollowedCalls) -> Self {
        let probed = LoanDepth::at(Self::PROBE_LAYERS);
        Self {
            offsets: callback
                .escapes()
                .into_iter()
                .filter(|(_, loan)| matches!(loan, RecordedLoan::Probe))
                .map(|(depth, _)| depth.offset_from(probed))
                .collect(),
            any_of_a_place: calls.may_lose_the_item(),
        }
    }

    pub fn beneath(self, layers: usize) -> Self {
        Self {
            offsets: self
                .offsets
                .into_iter()
                .filter_map(|offset| offset.checked_sub_unsigned(layers))
                .collect(),
            ..self
        }
    }

    pub fn whole() -> Self {
        Self {
            offsets: BTreeSet::from([0]),
            ..Self::default()
        }
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.offsets.extend(other.offsets);
        self.any_of_a_place |= other.any_of_a_place;
        self
    }

    pub fn of(&self, item: &Holdings) -> Holdings {
        let unfollowed = self
            .any_of_a_place
            .then(|| Holdings::from(LentByPlaces { held: item.clone() }));
        self.offsets
            .iter()
            .map(|offset| Self::moved(item.clone(), *offset))
            .chain(unfollowed)
            .fold(Holdings::default(), Holdings::merged)
    }

    fn moved(item: Holdings, offset: isize) -> Holdings {
        let step = if offset < 0 {
            |held: Holdings| held.referent()
        } else {
            Holdings::within
        };
        (0..offset.unsigned_abs()).fold(item, |held, _| step(held))
    }
}

#[cfg(test)]
mod tests {
    use super::ItemReads;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;

    struct ReadsFixture;

    impl ReadsFixture {
        fn contents() -> Holdings {
            Holdings::from(LoanId::new(1))
        }

        fn item() -> Holdings {
            Self::contents()
                .within()
                .merged(Holdings::from(LoanId::new(2)))
        }
    }

    #[test]
    fn a_callback_that_reads_nothing_of_its_item_holds_nothing_of_it() {
        let held = ItemReads::default().of(&ReadsFixture::item());
        assert_eq!(held, Holdings::default());
    }

    #[test]
    fn a_callback_that_reads_beneath_its_item_holds_only_what_the_item_holds() {
        let beneath = ItemReads::whole().beneath(1);
        assert_eq!(beneath.of(&ReadsFixture::item()), ReadsFixture::contents());
    }

    #[test]
    fn merged_reads_hold_what_either_callback_holds() {
        let either = ItemReads::whole().merged(ItemReads::whole().beneath(1));
        assert_eq!(
            either.of(&ReadsFixture::item()),
            ReadsFixture::item().merged(ReadsFixture::contents())
        );
    }
}
