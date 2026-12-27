use super::slot::Slot;
use super::slot_move::SlotMove;
use super::slot_origin::{SlotOrigin, TypeSlot};

pub struct OutlivedMoves<'s, 't> {
    slots: &'s [TypeSlot<'t>],
}

impl<'s, 't> OutlivedMoves<'s, 't> {
    pub fn new(slots: &'s [TypeSlot<'t>]) -> Self {
        Self { slots }
    }

    pub fn onto_each_reference(
        &self,
        target_of: &impl Fn(&TypeSlot<'t>) -> Slot,
    ) -> impl Iterator<Item = SlotMove> {
        self.slots.iter().flat_map(move |held| {
            self.references_above(held)
                .map(move |reference| SlotMove::landing(held.region(), target_of(reference)))
        })
    }

    pub fn from_beneath(
        &self,
        reference: &TypeSlot<'t>,
        target: Slot,
    ) -> impl Iterator<Item = SlotMove> {
        (self.slots.iter())
            .filter(|held| held.is_beneath(reference))
            .map(move |held| SlotMove::landing(held.region(), target))
    }

    fn references_above(&self, held: &'s TypeSlot<'t>) -> impl Iterator<Item = &'s TypeSlot<'t>> {
        self.slots.iter().filter(|reference| {
            matches!(reference.origin, SlotOrigin::Lifetime(_)) && held.is_beneath(reference)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::OutlivedMoves;
    use crate::ownership::loan_slots::slot_origin::{SlotOrigin, TypeSlot};
    use crate::ownership::loan_slots::{Slot, SlotMove, SlotPath};
    use crate::types::{GenericId, Lifetime};

    struct NestedFixture {
        slots: [TypeSlot<'static>; 2],
    }

    impl NestedFixture {
        const HELD: TypeSlot<'static> = TypeSlot {
            slot: Slot::REFERENT,
            origin: Self::REFERENCE,
        };
        const REFERENCE: SlotOrigin<'static> = SlotOrigin::Lifetime(Lifetime::Elided);

        fn beneath(outer: SlotOrigin<'static>) -> Self {
            let outer = TypeSlot {
                slot: Slot::TOP,
                origin: outer,
            };
            Self {
                slots: [outer, Self::HELD],
            }
        }

        fn onto_each_reference(&self) -> Vec<SlotMove> {
            (OutlivedMoves::new(&self.slots))
                .onto_each_reference(&|reference| reference.slot)
                .collect()
        }
    }

    #[test]
    fn only_a_reference_outlives_what_is_beneath_it() {
        let landed = SlotMove::landing(Slot::REFERENT, Slot::TOP);
        let reference = NestedFixture::beneath(NestedFixture::REFERENCE);
        let variable = NestedFixture::beneath(SlotOrigin::Generic(GenericId::new(0)));
        assert_eq!(reference.onto_each_reference(), [landed]);
        assert_eq!(variable.onto_each_reference(), []);
    }

    #[test]
    fn a_target_beneath_a_slot_takes_what_the_reference_outlives_beneath_it() {
        let nested = NestedFixture::beneath(NestedFixture::REFERENCE);
        let target = Slot::beneath(SlotPath::REFERENT);
        let moves: Vec<SlotMove> = OutlivedMoves::new(&nested.slots)
            .from_beneath(&nested.slots[0], target)
            .collect();
        assert_eq!(moves, [SlotMove::landing(Slot::REFERENT, target)]);
    }
}
