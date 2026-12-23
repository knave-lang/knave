use super::holdings::Holdings;
use crate::core::ReferenceKind;
use crate::ownership::loan_slots::{PlaceLinks, SlotLinks};

pub struct PlaceHoldings {
    root: Holdings,
    links: PlaceLinks,
}

impl PlaceHoldings {
    pub fn is_empty(&self) -> bool {
        self.root.is_empty()
    }

    pub fn referent(self, crossed: ReferenceKind) -> Self {
        Self {
            links: self.links.referent(crossed),
            ..self
        }
    }

    pub fn part(self, links: &SlotLinks) -> Self {
        Self {
            links: self.links.part(links),
            ..self
        }
    }

    pub fn borrowed_when_read(self) -> Self {
        Self {
            links: self.links.borrowed_when_read(),
            ..self
        }
    }

    pub fn read(self) -> Holdings {
        self.root.moved(&self.links.read())
    }

    pub fn reference(self) -> Holdings {
        self.root.moved(&self.links.reference())
    }

    pub fn borrowed(self) -> Holdings {
        self.root.moved(&self.links.borrowed())
    }
}

impl From<Holdings> for PlaceHoldings {
    fn from(root: Holdings) -> Self {
        Self {
            root,
            links: PlaceLinks::whole(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PlaceHoldings;
    use crate::core::ReferenceKind;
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
            PlaceHoldings::from(reference).referent(ReferenceKind::Shared)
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
