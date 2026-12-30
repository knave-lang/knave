use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loan_slots::SlotLinks;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::value_regions::ValueRegions;

#[derive(Default)]
pub struct ReplacedValues {
    values: FxHashSet<BindingId>,
    regions_at_drops: Option<ValueRegions>,
}

impl ReplacedValues {
    pub fn replace(&mut self, value: BindingId) {
        self.values.insert(value);
    }

    pub fn note_flow(&mut self, into: BindingId, held: &Holdings, before: &ValueRegions) {
        if self.are_read_by(held) && self.regions_at_drops.is_none() {
            self.regions_at_drops = Some(before.clone());
        }
        if let Some(mut regions) = self.regions_at_drops.take() {
            regions.flow_into(into, &self.left_out_of(held.clone()));
            self.regions_at_drops = Some(regions);
        }
    }

    pub fn left_out_of(&self, held: Holdings) -> Holdings {
        if !self.are_read_by(&held) {
            return held;
        }
        let loans = held.loans().map(Holdings::from);
        let values = (held.known().values())
            .filter(|value| !self.values.contains(&value.binding()))
            .map(Holdings::from);
        let captures = held.clone().moved(&SlotLinks::default());
        loans.chain(values).fold(captures, Holdings::merged)
    }

    pub fn regions_at_drops(self) -> Option<ValueRegions> {
        self.regions_at_drops.map(ValueRegions::resolved)
    }

    fn are_read_by(&self, held: &Holdings) -> bool {
        (held.known().values()).any(|value| self.values.contains(&value.binding()))
    }
}

#[cfg(test)]
mod tests {
    use super::ReplacedValues;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::value_regions::ValueRegions;

    struct ReplacedFixture {
        replaced: ReplacedValues,
    }

    impl ReplacedFixture {
        fn source() -> BindingId {
            BindingId::from_index(1)
        }

        fn holder() -> BindingId {
            BindingId::from_index(2)
        }

        fn read_from_the_source() -> Holdings {
            Holdings::from(HeldValue::of(Self::source()))
        }

        fn unreplaced() -> Self {
            Self {
                replaced: ReplacedValues::default(),
            }
        }

        fn with(value: BindingId) -> Self {
            let mut fixture = Self::unreplaced();
            fixture.replaced.replace(value);
            fixture
        }

        fn loans_of_the_holder(mut self) -> Option<usize> {
            let mut before = ValueRegions::default();
            before.flow_into(Self::source(), &Holdings::from(LoanId::Lent(0)));
            (self.replaced).note_flow(Self::holder(), &Self::read_from_the_source(), &before);
            let at_drops = self.replaced.regions_at_drops()?;
            let held = Holdings::from(HeldValue::of(Self::holder()));
            Some(at_drops.slotted(&held).count())
        }
    }

    #[test]
    fn a_borrow_read_out_of_a_replaced_value_is_left_out() {
        let fixture = ReplacedFixture::with(ReplacedFixture::source());
        let held = ReplacedFixture::read_from_the_source();
        assert!(fixture.replaced.left_out_of(held).is_empty());
    }

    #[test]
    fn a_borrow_read_out_of_another_value_stays() {
        let fixture = ReplacedFixture::with(ReplacedFixture::holder());
        let held = ReplacedFixture::read_from_the_source();
        assert_eq!(fixture.replaced.left_out_of(held.clone()), held);
    }

    #[test]
    fn a_borrow_stays_where_no_value_is_replaced() {
        let held = ReplacedFixture::read_from_the_source();
        let fixture = ReplacedFixture::unreplaced();
        assert_eq!(fixture.replaced.left_out_of(held.clone()), held);
    }

    #[test]
    fn a_flow_out_of_a_replaced_value_carries_no_loan() {
        let fixture = ReplacedFixture::with(ReplacedFixture::source());
        assert_eq!(fixture.loans_of_the_holder(), Some(0));
    }

    #[test]
    fn the_regions_stay_as_they_are_without_an_outdated_flow() {
        let replaced_elsewhere = ReplacedFixture::with(ReplacedFixture::holder());
        assert_eq!(replaced_elsewhere.loans_of_the_holder(), None);
        assert_eq!(ReplacedFixture::unreplaced().loans_of_the_holder(), None);
    }

    #[test]
    fn a_loan_beside_a_borrow_read_out_of_a_replaced_value_stays() {
        let fixture = ReplacedFixture::with(ReplacedFixture::source());
        let loan = Holdings::from(LoanId::Lent(0));
        let held = ReplacedFixture::read_from_the_source().merged(loan.clone());
        assert_eq!(fixture.replaced.left_out_of(held), loan);
    }

    #[test]
    fn a_later_flow_reaches_the_regions_at_drops() {
        let mut fixture = ReplacedFixture::with(ReplacedFixture::source());
        let before = ValueRegions::default();
        let read = ReplacedFixture::read_from_the_source();
        (fixture.replaced).note_flow(ReplacedFixture::holder(), &read, &before);
        let loan = Holdings::from(LoanId::Lent(0));
        (fixture.replaced).note_flow(ReplacedFixture::holder(), &loan, &before);
        let at_drops = fixture
            .replaced
            .regions_at_drops()
            .expect("an outdated flow");
        assert_eq!(at_drops.held().count(), 1);
    }

    #[test]
    fn a_second_outdated_flow_leaves_the_loan_out_of_the_first() {
        let mut fixture = ReplacedFixture::with(ReplacedFixture::source());
        let read = ReplacedFixture::read_from_the_source();
        (fixture.replaced).note_flow(ReplacedFixture::holder(), &read, &ValueRegions::default());
        let mut before_the_second = ValueRegions::default();
        let loan = Holdings::from(LoanId::Lent(0));
        before_the_second.flow_into(ReplacedFixture::holder(), &loan);
        (fixture.replaced).note_flow(ReplacedFixture::holder(), &read, &before_the_second);
        let at_drops = fixture
            .replaced
            .regions_at_drops()
            .expect("an outdated flow");
        let held = Holdings::from(HeldValue::of(ReplacedFixture::holder()));
        assert_eq!(at_drops.slotted(&held).count(), 0);
    }
}
