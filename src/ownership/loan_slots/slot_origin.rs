use super::slot::Slot;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotOrigin<'t> {
    Lifetime(Lifetime),
    Generic(GenericId),
    Function(&'t Type),
    Captures,
}

impl SlotOrigin<'_> {
    pub fn is_named(&self) -> bool {
        matches!(
            self,
            Self::Lifetime(Lifetime::Written(_)) | Self::Generic(_)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeSlot<'t> {
    pub slot: Slot,
    pub origin: SlotOrigin<'t>,
}

impl TypeSlot<'_> {
    pub fn is_beneath(&self, reference: &Self) -> bool {
        self.slot != reference.slot
            && self
                .slot
                .within(Slot::beneath(reference.slot.path()))
                .is_some()
    }

    pub fn references_above<'s>(&'s self, slots: &'s [Self]) -> impl Iterator<Item = &'s Self> {
        slots.iter().filter(|reference| {
            matches!(reference.origin, SlotOrigin::Lifetime(_)) && self.is_beneath(reference)
        })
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
    use crate::ownership::loan_slots::{Slot, SlotPath};
    use crate::types::{GenericId, Lifetime};

    struct SlotFixture;

    impl SlotFixture {
        const REFERENCE: SlotOrigin<'static> = SlotOrigin::Lifetime(Lifetime::Elided);

        fn type_variable() -> SlotOrigin<'static> {
            SlotOrigin::Generic(GenericId::new(0))
        }

        fn at_the_top(origin: SlotOrigin<'static>) -> TypeSlot<'static> {
            TypeSlot {
                slot: Slot::TOP,
                origin,
            }
        }

        fn at_the_referent(origin: SlotOrigin<'static>) -> TypeSlot<'static> {
            TypeSlot {
                slot: Slot::exact(SlotPath::REFERENT),
                origin,
            }
        }
    }

    #[test]
    fn only_a_reference_outlives_what_is_beneath_it() {
        let held = SlotFixture::at_the_referent(SlotFixture::REFERENCE);
        let reference = [SlotFixture::at_the_top(SlotFixture::REFERENCE)];
        let variable = [SlotFixture::at_the_top(SlotFixture::type_variable())];
        assert_eq!(held.references_above(&reference).count(), 1);
        assert_eq!(held.references_above(&variable).count(), 0);
    }

    #[test]
    fn a_reference_is_its_own_region_and_a_type_variable_reaches_beneath_itself() {
        let reference = SlotFixture::at_the_top(SlotFixture::REFERENCE);
        let variable = SlotFixture::at_the_top(SlotFixture::type_variable());
        assert_eq!(reference.region(), Slot::TOP);
        assert_eq!(variable.region(), Slot::beneath(SlotPath::TOP));
    }
}
