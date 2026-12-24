use super::holdings::Holdings;
use crate::core::ReferenceKind;
use crate::ownership::loan_slots::{AddedReference, PlaceLinks, SlotLinks, SlotMove};

pub struct PlaceHoldings {
    root: Holdings,
    part: Option<Box<PlaceLinks>>,
}

impl PlaceHoldings {
    pub fn is_empty(&self) -> bool {
        self.root.is_empty()
    }

    pub fn referent(self, crossed: ReferenceKind) -> Self {
        self.linked(|links| links.referent(crossed))
    }

    pub fn part(self, links: &SlotLinks) -> Self {
        self.linked(|place| place.part(links))
    }

    pub fn with(self, added: AddedReference) -> Self {
        self.linked(|links| links.with(added))
    }

    pub fn dereferenced(self) -> Self {
        self.linked(PlaceLinks::dereferenced)
    }

    fn linked(self, link: impl FnOnce(PlaceLinks) -> PlaceLinks) -> Self {
        if self.is_empty() {
            return self;
        }
        let place = self.part.map_or_else(PlaceLinks::whole, |links| *links);
        Self {
            part: Some(Box::new(link(place))),
            ..self
        }
    }

    pub fn read(self) -> Holdings {
        match self.part {
            Some(links) => self.root.moved(&links.read()),
            None => self.root,
        }
    }

    pub fn reference(self) -> Holdings {
        match self.part {
            Some(links) => self.root.moved(&links.reference()),
            None => self.root,
        }
    }

    pub fn borrowed(self) -> Holdings {
        match self.part {
            Some(links) => self.root.moved(&links.borrowed()),
            None => self.root.moved(&SlotMove::INTO_A_REFERENCE.into()),
        }
    }
}

impl From<Holdings> for PlaceHoldings {
    fn from(root: Holdings) -> Self {
        Self { root, part: None }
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
