use super::holdings::Holdings;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};

#[derive(Clone)]
pub struct PlaceHoldings {
    through: Holdings,
    stored: Holdings,
    borrowed_when_read: bool,
}

impl PlaceHoldings {
    pub fn is_empty(&self) -> bool {
        self.through.is_empty() && self.stored.is_empty()
    }

    pub fn referent(self) -> Self {
        Self {
            through: self
                .through
                .merged(self.stored.moved(&SlotMove::TOP_ONLY.into())),
            stored: self.stored.moved(&SlotMove::TO_THE_REFERENT.into()),
            ..self
        }
    }

    pub fn part(self, links: &SlotLinks) -> Self {
        Self {
            stored: self.stored.moved(links),
            borrowed_when_read: false,
            ..self
        }
    }

    pub fn borrowed_when_read(self) -> Self {
        Self {
            borrowed_when_read: true,
            ..self
        }
    }

    pub fn read(self) -> Holdings {
        self.stored
    }

    pub fn reference(self) -> Holdings {
        if self.borrowed_when_read {
            self.borrowed()
        } else {
            self.stored.merged(self.through)
        }
    }

    pub fn borrowed(self) -> Holdings {
        self.stored
            .moved(&SlotMove::INTO_A_REFERENCE.into())
            .merged(self.through)
    }
}

impl From<Holdings> for PlaceHoldings {
    fn from(stored: Holdings) -> Self {
        Self {
            through: Holdings::default(),
            stored,
            borrowed_when_read: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PlaceHoldings;
    use crate::ownership::loan_slots::{Slot, SlotMove, SlotPath};
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;

    struct PlaceFixture;

    impl PlaceFixture {
        const OUTER: LoanId = LoanId::new(0);
        const INNER: LoanId = LoanId::new(1);

        fn behind_a_reference() -> PlaceHoldings {
            let reference = Holdings::from(Self::INNER)
                .moved(&SlotMove::INTO_A_REFERENCE.into())
                .merged(Holdings::from(Self::OUTER));
            PlaceHoldings::from(reference).referent()
        }

        fn loans(held: Holdings) -> Vec<(Slot, LoanId)> {
            held.loans().collect()
        }
    }

    #[test]
    fn a_value_read_from_a_place_leaves_the_references_that_led_to_it() {
        let read = PlaceFixture::behind_a_reference().read();
        assert_eq!(
            PlaceFixture::loans(read),
            [(Slot::TOP, PlaceFixture::INNER)]
        );
    }

    #[test]
    fn a_borrow_of_a_place_holds_the_references_that_led_to_it_at_its_top() {
        let borrowed = PlaceFixture::behind_a_reference().borrowed();
        assert_eq!(
            PlaceFixture::loans(borrowed),
            [
                (Slot::TOP, PlaceFixture::OUTER),
                (Slot::exact(SlotPath::REFERENT), PlaceFixture::INNER)
            ]
        );
    }
}
