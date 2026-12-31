use super::slot_step::SlotStep;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotPath {
    steps_above_length: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JoinedPath {
    Whole(SlotPath),
    CutShort(SlotPath),
}

impl SlotPath {
    const LENGTH_BITS: u32 = 4;
    pub const TOP: Self = Self::of(0, 0);
    pub const REFERENT: Self = Self::of(SlotStep::REFERENT, 1);
    pub const FIRST_ARGUMENT: Self = Self::of(SlotStep::FIRST_ARGUMENT, 1);
    pub const LONGEST: u32 = (u64::BITS - Self::LENGTH_BITS) / SlotStep::BITS;

    const fn of(steps: u64, length: u32) -> Self {
        Self {
            steps_above_length: steps << Self::LENGTH_BITS | length as u64,
        }
    }

    const fn steps(self) -> u64 {
        self.steps_above_length >> Self::LENGTH_BITS
    }

    const fn length(self) -> u32 {
        (self.steps_above_length & ((1 << Self::LENGTH_BITS) - 1)) as u32
    }

    pub fn is_top(self) -> bool {
        self.length() == 0
    }

    pub fn references(self) -> usize {
        (0..self.length())
            .filter(|index| self.code_at(*index) == SlotStep::REFERENT)
            .count()
    }

    fn code_at(self, index: u32) -> u64 {
        (self.steps() >> (index * SlotStep::BITS)) & ((1 << SlotStep::BITS) - 1)
    }

    pub fn step(self, step: SlotStep) -> JoinedPath {
        match step.code() {
            Some(code) => self.join(Self::of(code, 1)),
            None => JoinedPath::CutShort(self),
        }
    }

    pub fn join(self, rest: Self) -> JoinedPath {
        let length = self.length() + rest.length();
        if self.length() == Self::LONGEST {
            return if rest.is_top() {
                JoinedPath::Whole(self)
            } else {
                JoinedPath::CutShort(self)
            };
        }
        let steps = self.steps() | rest.steps() << (self.length() * SlotStep::BITS);
        if length <= Self::LONGEST {
            JoinedPath::Whole(Self::of(steps, length))
        } else {
            JoinedPath::CutShort(Self::first(steps, Self::LONGEST))
        }
    }

    pub fn after(self, prefix: Self) -> Option<Self> {
        let length = self.length().checked_sub(prefix.length())?;
        if Self::first(self.steps(), prefix.length()) != prefix {
            return None;
        }
        if length == 0 {
            return Some(Self::TOP);
        }
        Some(Self::of(
            self.steps() >> (prefix.length() * SlotStep::BITS),
            length,
        ))
    }

    fn first(steps: u64, length: u32) -> Self {
        Self::of(steps & ((1 << (length * SlotStep::BITS)) - 1), length)
    }
}

#[cfg(test)]
impl JoinedPath {
    pub fn path(self) -> SlotPath {
        match self {
            Self::Whole(path) | Self::CutShort(path) => path,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{JoinedPath, SlotPath};
    use crate::ownership::loan_slots::SlotStep;

    struct PathFixture;

    impl PathFixture {
        fn path(steps: &[SlotStep]) -> SlotPath {
            steps
                .iter()
                .fold(SlotPath::TOP, |path, step| path.step(*step).path())
        }

        fn longest() -> SlotPath {
            (0..SlotPath::LONGEST).fold(SlotPath::TOP, |path, _| {
                path.step(SlotStep::Argument(14)).path()
            })
        }
    }

    #[test]
    fn a_joined_path_gives_back_its_rest_after_its_prefix() {
        let prefix = PathFixture::path(&[SlotStep::Referent, SlotStep::Argument(1)]);
        let rest = PathFixture::path(&[SlotStep::Lifetime(2), SlotStep::Referent]);
        let JoinedPath::Whole(joined) = prefix.join(rest) else {
            panic!("four steps fit in a path");
        };
        assert_eq!(joined.after(prefix), Some(rest));
        assert_eq!(joined.after(joined), Some(SlotPath::TOP));
        assert_eq!(joined.after(rest), None);
        assert_eq!(prefix.after(joined), None);
    }

    #[test]
    fn paths_of_one_length_with_other_steps_are_no_prefix_of_each_other() {
        let first = PathFixture::path(&[SlotStep::Argument(0)]);
        let second = PathFixture::path(&[SlotStep::Argument(1)]);
        assert_eq!(first.after(second), None);
    }

    #[test]
    fn a_path_past_the_longest_is_cut_short() {
        let longest = PathFixture::longest();
        assert_eq!(longest.join(SlotPath::TOP), JoinedPath::Whole(longest));
        assert_eq!(
            longest.step(SlotStep::Referent),
            JoinedPath::CutShort(longest)
        );
        let first = PathFixture::path(&[SlotStep::Argument(14)]);
        assert_eq!(first.join(longest), JoinedPath::CutShort(longest));
        assert_eq!(longest.after(longest), Some(SlotPath::TOP));
    }

    #[test]
    fn a_step_with_no_code_cuts_the_path_short() {
        assert_eq!(
            SlotPath::REFERENT.step(SlotStep::Argument(99)),
            JoinedPath::CutShort(SlotPath::REFERENT)
        );
    }

    #[test]
    fn a_path_counts_only_its_references() {
        let path = PathFixture::path(&[
            SlotStep::Referent,
            SlotStep::Argument(1),
            SlotStep::Referent,
        ]);
        assert_eq!((SlotPath::TOP.references(), path.references()), (0, 2));
    }
}
