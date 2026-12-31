use super::slot::Slot;
use super::slot_path::{JoinedPath, SlotPath};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Landing {
    AtTarget,
    KeepingItsPath,
    AnywhereBeneath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotMove {
    from: Slot,
    to: SlotPath,
    landing: Landing,
}

impl SlotMove {
    pub const STAY: Self = Self::subtree(Slot::TOP, Slot::TOP);
    pub const INTO_A_REFERENCE: Self = Self::subtree(Slot::TOP, Slot::REFERENT);
    pub const TO_THE_REFERENT: Self = Self::subtree(Slot::REFERENT, Slot::TOP);
    pub const BENEATH_THE_TOP: Self = Self::subtree(Slot::REFERENT, Slot::REFERENT);
    pub const OUT_OF_THE_FIRST_ARGUMENT: Self = Self::subtree(Slot::FIRST_ARGUMENT, Slot::TOP);
    pub const TOP_ONLY: Self = Self::landing(Slot::TOP, Slot::TOP);
    pub const ONTO_THE_TOP: Self = Self::landing(Slot::ANYWHERE, Slot::TOP);
    pub const ANYWHERE: Self = Self::landing(Slot::ANYWHERE, Slot::ANYWHERE);

    pub const fn subtree(from: Slot, target: Slot) -> Self {
        let region = Slot::beneath(from.path());
        if from.is_exact() && target.is_exact() {
            Self::new(region, target.path(), Landing::KeepingItsPath)
        } else {
            Self::scattered(region, target.path())
        }
    }

    pub const fn landing(from: Slot, target: Slot) -> Self {
        if target.is_exact() {
            Self::new(from, target.path(), Landing::AtTarget)
        } else {
            Self::scattered(from, target.path())
        }
    }

    pub const fn scattered(from: Slot, to: SlotPath) -> Self {
        Self::new(from, to, Landing::AnywhereBeneath)
    }

    const fn new(from: Slot, to: SlotPath, landing: Landing) -> Self {
        Self { from, to, landing }
    }

    pub fn keeps_slots_exact(self) -> bool {
        self.landing != Landing::AnywhereBeneath
    }

    pub fn carry(self, slot: Slot) -> Option<Slot> {
        let rest = slot.within(self.from)?;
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
        Some(Self::landing(self.from, next.carry(landed)?))
    }

    fn keeping_then(self, next: Self) -> Option<Self> {
        match next.from.path().after(self.to) {
            Some(narrower) => Some(self.narrowed_then(narrower, next)),
            None => self.widened_then(next),
        }
    }

    fn narrowed_then(self, narrower: SlotPath, next: Self) -> Self {
        match self.from.path().join(narrower) {
            JoinedPath::Whole(path) if next.from.is_exact() => Self {
                from: Slot::exact(path),
                ..next
            },
            JoinedPath::Whole(path) => Self {
                from: Slot::beneath(path),
                ..next
            },
            JoinedPath::CutShort(path) => Self::scattered(Slot::beneath(path), next.to),
        }
    }

    fn widened_then(self, next: Self) -> Option<Self> {
        let rest = Slot::beneath(self.to).within(next.from)?;
        Some(match next.landing {
            Landing::KeepingItsPath => match next.to.join(rest.path()) {
                JoinedPath::Whole(to) => Self { to, ..self },
                JoinedPath::CutShort(to) => Self::scattered(self.from, to),
            },
            _ => Self {
                from: self.from,
                ..next
            },
        })
    }

    pub fn reversed(self) -> Self {
        let from = match self.landing {
            Landing::AtTarget => Slot::exact(self.to),
            Landing::KeepingItsPath => {
                return Self::subtree(Slot::exact(self.to), Slot::exact(self.from.path()));
            }
            Landing::AnywhereBeneath => Slot::beneath(self.to),
        };
        Self::landing(from, self.from)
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
                            SlotMove::subtree(Slot::exact(from), Slot::exact(to)),
                            SlotMove::landing(Slot::exact(from), Slot::exact(to)),
                            SlotMove::landing(Slot::beneath(from), Slot::exact(to)),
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
    fn a_subtree_with_an_unknown_end_scatters_over_its_target() {
        let argument = MoveFixture::argument(0);
        let scattered = SlotMove::scattered(Slot::ANYWHERE, argument);
        let ends = [
            (Slot::TOP, Slot::beneath(argument)),
            (Slot::ANYWHERE, Slot::exact(argument)),
        ];
        for (from, target) in ends {
            assert_eq!(SlotMove::subtree(from, target), scattered);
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
