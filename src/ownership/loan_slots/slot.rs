use super::slot_path::{JoinedPath, SlotPath};
use super::slot_step::SlotStep;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reach {
    Exact,
    Beneath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Slot {
    path: SlotPath,
    reach: Reach,
}

impl Slot {
    pub const TOP: Self = Self::exact(SlotPath::TOP);
    pub const REFERENT: Self = Self::exact(SlotPath::REFERENT);
    pub const ANYWHERE: Self = Self::beneath(SlotPath::TOP);

    pub const fn exact(path: SlotPath) -> Self {
        Self {
            path,
            reach: Reach::Exact,
        }
    }

    pub const fn beneath(path: SlotPath) -> Self {
        Self {
            path,
            reach: Reach::Beneath,
        }
    }

    pub const fn path(self) -> SlotPath {
        self.path
    }

    pub const fn at(self, path: SlotPath) -> Self {
        Self { path, ..self }
    }

    pub const fn is_exact(self) -> bool {
        matches!(self.reach, Reach::Exact)
    }

    pub fn step(self, step: SlotStep) -> Self {
        if !self.is_exact() {
            return self;
        }
        match self.path.step(step) {
            JoinedPath::Whole(path) => Self::exact(path),
            JoinedPath::CutShort(path) => Self::beneath(path),
        }
    }

    pub fn under(self, prefix: SlotPath) -> Self {
        match prefix.join(self.path) {
            JoinedPath::Whole(path) => Self { path, ..self },
            JoinedPath::CutShort(path) => Self::beneath(path),
        }
    }

    pub fn within(self, region: Self) -> Option<Self> {
        match self.path.after(region.path) {
            Some(rest) if rest.is_top() || !region.is_exact() => Some(Self { path: rest, ..self }),
            None if !self.is_exact() && region.path.after(self.path).is_some() => {
                Some(Self::ANYWHERE)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Slot;
    use crate::ownership::loan_slots::{SlotPath, SlotStep};

    struct SlotFixture;

    impl SlotFixture {
        fn argument(index: usize) -> SlotPath {
            SlotPath::TOP.step(SlotStep::Argument(index)).path()
        }
    }

    #[test]
    fn an_exact_region_takes_only_its_own_slot() {
        let first = Slot::exact(SlotFixture::argument(0));
        let deeper = Slot::exact(SlotPath::REFERENT).under(SlotFixture::argument(0));
        assert_eq!(first.within(first), Some(Slot::TOP));
        assert_eq!(deeper.within(first), None);
        assert_eq!(Slot::TOP.within(first), None);
    }

    #[test]
    fn a_region_takes_each_slot_beneath_it_with_the_rest_of_its_path() {
        let region = Slot::beneath(SlotFixture::argument(0));
        let deeper = Slot::exact(SlotPath::REFERENT).under(SlotFixture::argument(0));
        assert_eq!(deeper.within(region), Some(Slot::exact(SlotPath::REFERENT)));
        assert_eq!(Slot::exact(SlotFixture::argument(1)).within(region), None);
    }

    #[test]
    fn a_slot_that_may_be_anywhere_is_in_every_region() {
        let exact = Slot::exact(SlotFixture::argument(1));
        assert_eq!(Slot::ANYWHERE.within(exact), Some(Slot::ANYWHERE));
    }

    #[test]
    fn a_slot_past_the_longest_path_may_be_anywhere_beneath_it() {
        let deep =
            (0..=SlotPath::LONGEST).fold(Slot::TOP, |slot, _| slot.under(SlotPath::REFERENT));
        assert!(!deep.is_exact());
    }
}
