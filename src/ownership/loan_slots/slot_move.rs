use super::slot::Slot;
use super::slot_path::{JoinedPath, SlotPath};
use super::slot_step::SlotStep;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Landing {
    AtTarget,
    KeepingItsPath,
    AnywhereBeneath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotMove {
    from: SlotPath,
    to: SlotPath,
    from_exactly: bool,
    landing: Landing,
}

impl SlotMove {
    pub const STAY: Self = Self::subtree(SlotPath::TOP, SlotPath::TOP);
    pub const INTO_A_REFERENCE: Self = Self::subtree(SlotPath::TOP, SlotPath::REFERENT);
    pub const TO_THE_REFERENT: Self = Self::subtree(SlotPath::REFERENT, SlotPath::TOP);
    pub const BENEATH_THE_TOP: Self = Self::subtree(SlotPath::REFERENT, SlotPath::REFERENT);
    pub const TOP_ONLY: Self = Self::onto(Slot::TOP, SlotPath::TOP);
    pub const ANYWHERE: Self = Self::scattered(Slot::ANYWHERE, SlotPath::TOP);

    pub const fn subtree(from: SlotPath, to: SlotPath) -> Self {
        Self::from_slot(Slot::beneath(from), to, Landing::KeepingItsPath)
    }

    pub const fn onto(from: Slot, to: SlotPath) -> Self {
        Self::from_slot(from, to, Landing::AtTarget)
    }

    pub const fn scattered(from: Slot, to: SlotPath) -> Self {
        Self::from_slot(from, to, Landing::AnywhereBeneath)
    }

    const fn from_slot(from: Slot, to: SlotPath, landing: Landing) -> Self {
        Self {
            from: from.path(),
            to,
            from_exactly: from.is_exact(),
            landing,
        }
    }

    const fn source(self) -> Slot {
        if self.from_exactly {
            Slot::exact(self.from)
        } else {
            Slot::beneath(self.from)
        }
    }

    pub fn out_of_the_first_argument() -> Self {
        let argument = SlotPath::TOP.step(SlotStep::Argument(0)).path();
        Self::subtree(argument, SlotPath::TOP)
    }

    pub fn carry(self, slot: Slot) -> Option<Slot> {
        let rest = slot.within(self.source())?;
        Some(match self.landing {
            Landing::AtTarget => Slot::exact(self.to),
            Landing::KeepingItsPath => rest.under(self.to),
            Landing::AnywhereBeneath => Slot::beneath(self.to),
        })
    }

    pub fn then(self, next: Self) -> Option<Self> {
        match self.landing {
            Landing::KeepingItsPath => self.keeping_then(next),
            Landing::AtTarget => self.landed_then(Slot::exact(self.to), next),
            Landing::AnywhereBeneath => self.landed_then(Slot::beneath(self.to), next),
        }
    }

    fn landed_then(self, landed: Slot, next: Self) -> Option<Self> {
        Some(Self::landing_at(self.source(), next.carry(landed)?))
    }

    fn landing_at(from: Slot, target: Slot) -> Self {
        if target.is_exact() {
            Self::onto(from, target.path())
        } else {
            Self::scattered(from, target.path())
        }
    }

    fn keeping_then(self, next: Self) -> Option<Self> {
        match next.from.after(self.to) {
            Some(narrower) => Some(self.narrowed_then(narrower, next)),
            None => self.widened_then(next),
        }
    }

    fn narrowed_then(self, narrower: SlotPath, next: Self) -> Self {
        let from = match self.from.join(narrower) {
            JoinedPath::Whole(path) => path,
            JoinedPath::CutShort(path) => {
                return Self::scattered(Slot::beneath(path), next.to);
            }
        };
        Self { from, ..next }
    }

    fn widened_then(self, next: Self) -> Option<Self> {
        let rest = Slot::beneath(self.to).within(next.source())?;
        Some(match next.landing {
            Landing::KeepingItsPath => match next.to.join(rest.path()) {
                JoinedPath::Whole(to) => Self { to, ..self },
                JoinedPath::CutShort(to) => Self::scattered(self.source(), to),
            },
            _ => Self {
                from: self.from,
                from_exactly: self.from_exactly,
                ..next
            },
        })
    }

    pub fn reversed(self) -> Self {
        let from = match self.landing {
            Landing::AtTarget => Slot::exact(self.to),
            Landing::KeepingItsPath => {
                return Self::subtree(self.to, self.from);
            }
            Landing::AnywhereBeneath => Slot::beneath(self.to),
        };
        Self::landing_at(from, self.source())
    }
}

#[cfg(test)]
mod tests {
    use super::SlotMove;
    use crate::ownership::loan_slots::{Slot, SlotPath, SlotStep};

    struct MoveFixture;

    impl MoveFixture {
        fn argument(index: usize) -> SlotPath {
            SlotPath::TOP.step(SlotStep::Argument(index)).path()
        }

        fn beneath_argument(index: usize) -> SlotPath {
            Self::argument(index).join(SlotPath::REFERENT).path()
        }

        fn moves() -> Vec<SlotMove> {
            let places = [
                SlotPath::TOP,
                SlotPath::REFERENT,
                Self::argument(0),
                Self::argument(1),
                Self::beneath_argument(0),
            ];
            places
                .into_iter()
                .flat_map(|from| {
                    places.into_iter().flat_map(move |to| {
                        [
                            SlotMove::subtree(from, to),
                            SlotMove::onto(Slot::exact(from), to),
                            SlotMove::onto(Slot::beneath(from), to),
                            SlotMove::scattered(Slot::exact(from), to),
                            SlotMove::scattered(Slot::beneath(from), to),
                        ]
                    })
                })
                .collect()
        }

        fn slots() -> Vec<Slot> {
            [
                SlotPath::TOP,
                SlotPath::REFERENT,
                Self::argument(0),
                Self::argument(1),
                Self::beneath_argument(0),
                Self::beneath_argument(1),
            ]
            .into_iter()
            .map(Slot::exact)
            .collect()
        }
    }

    #[test]
    fn two_moves_joined_carry_a_slot_where_one_after_the_other_carries_it() {
        for first in MoveFixture::moves() {
            for second in MoveFixture::moves() {
                for slot in MoveFixture::slots() {
                    let apart = first.carry(slot).and_then(|moved| second.carry(moved));
                    let joined = first.then(second).and_then(|both| both.carry(slot));
                    assert_eq!(joined, apart, "{first:?} then {second:?} on {slot:?}");
                }
            }
        }
    }

    #[test]
    fn a_reversed_move_leads_each_carried_slot_back_to_where_it_came_from() {
        for forward in MoveFixture::moves() {
            for slot in MoveFixture::slots() {
                let Some(carried) = forward.carry(slot) else {
                    continue;
                };
                let source = forward
                    .reversed()
                    .carry(carried)
                    .expect("a carried slot has a source");
                assert!(slot.within(source).is_some(), "{forward:?} on {slot:?}");
            }
        }
    }

    #[test]
    fn a_value_held_within_a_reference_and_read_back_stays_where_it_was() {
        assert_eq!(
            SlotMove::INTO_A_REFERENCE.then(SlotMove::TO_THE_REFERENT),
            Some(SlotMove::STAY)
        );
        assert_eq!(SlotMove::TO_THE_REFERENT.carry(Slot::TOP), None);
    }

    #[test]
    fn moves_past_the_longest_path_still_carry_their_slot() {
        let buried = (0..=SlotPath::LONGEST).fold(SlotMove::STAY, |held, _| {
            held.then(SlotMove::INTO_A_REFERENCE)
                .expect("a reference holds its referent")
        });
        assert!(buried.carry(Slot::TOP).is_some_and(|slot| !slot.is_exact()));
        let read = (0..=SlotPath::LONGEST).fold(SlotMove::STAY, |held, _| {
            held.then(SlotMove::TO_THE_REFERENT)
                .expect("a referent is in its reference")
        });
        assert!(read.carry(Slot::ANYWHERE).is_some());
    }
}
