use super::slot::Slot;
use super::slot_move::SlotMove;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotOrigin<'t> {
    Lifetime(Lifetime),
    Generic(GenericId),
    Function(&'t Type),
    Captures,
}

impl SlotOrigin<'_> {
    pub fn moved(&self, from: Slot, target: Slot) -> SlotMove {
        match self {
            Self::Lifetime(_) => SlotMove::landing(from, target),
            _ => SlotMove::subtree(from, target),
        }
    }

    pub fn is_named(&self) -> bool {
        matches!(
            self,
            Self::Lifetime(Lifetime::Written(_)) | Self::Generic(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeSlot<'t> {
    slot: Slot,
    origin: SlotOrigin<'t>,
}

impl<'t> TypeSlot<'t> {
    pub fn new(slot: Slot, origin: SlotOrigin<'t>) -> Self {
        Self { slot, origin }
    }

    pub fn slot(&self) -> Slot {
        self.slot
    }

    pub fn origin(&self) -> SlotOrigin<'t> {
        self.origin
    }

    pub fn scattered_over(&self, target: &Self) -> SlotMove {
        SlotMove::scattered(self.region(), target.slot.path())
    }

    pub fn is_beneath(&self, reference: &Self) -> bool {
        self.slot != reference.slot
            && self
                .slot
                .within(Slot::beneath(reference.slot.path()))
                .is_some()
    }

    pub fn region(&self) -> Slot {
        match self.origin {
            SlotOrigin::Lifetime(_) => self.slot,
            _ => Slot::beneath(self.slot.path()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SlotOrigin, TypeSlot};
    use crate::ownership::loan_slots::Slot;
    use crate::types::{GenericId, Lifetime};

    struct SlotFixture;

    impl SlotFixture {
        const REFERENCE: SlotOrigin<'static> = SlotOrigin::Lifetime(Lifetime::Elided);

        fn type_variable() -> SlotOrigin<'static> {
            SlotOrigin::Generic(GenericId::new(0))
        }

        fn at_the_top(origin: SlotOrigin<'static>) -> TypeSlot<'static> {
            TypeSlot::new(Slot::TOP, origin)
        }
    }

    #[test]
    fn a_reference_is_its_own_region_and_a_type_variable_reaches_beneath_itself() {
        let reference = SlotFixture::at_the_top(SlotFixture::REFERENCE);
        let variable = SlotFixture::at_the_top(SlotFixture::type_variable());
        assert_eq!(reference.region(), Slot::TOP);
        assert_eq!(variable.region(), Slot::ANYWHERE);
    }
}
