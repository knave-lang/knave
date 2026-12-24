use super::part_placement::PartPlacement;
use super::value_part::ValuePart;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartMoves {
    placements: Vec<PartPlacement>,
}

impl PartMoves {
    pub fn unchanged() -> Self {
        Self::from(vec![PartPlacement::UNMOVED])
    }

    pub fn spread() -> Self {
        Self::from(vec![PartPlacement::spread(
            ValuePart::WHOLE,
            ValuePart::WHOLE,
        )])
    }

    pub fn joined(mut self, other: Self) -> Self {
        self.placements.extend(other.placements);
        self
    }

    pub fn lose_everything(&self) -> bool {
        self.placements.is_empty()
    }

    pub fn change_nothing(&self) -> bool {
        self.placements == [PartPlacement::UNMOVED]
    }

    pub fn after(&self, first: &Self) -> Self {
        (first.placements.iter())
            .flat_map(|source| (self.placements.iter()).filter_map(|next| next.after(*source)))
            .collect::<Vec<_>>()
            .into()
    }

    pub fn placements(&self) -> impl Iterator<Item = PartPlacement> + '_ {
        self.placements.iter().copied()
    }
}

impl From<Vec<PartPlacement>> for PartMoves {
    fn from(placements: Vec<PartPlacement>) -> Self {
        Self { placements }
    }
}

impl From<PartPlacement> for PartMoves {
    fn from(placement: PartPlacement) -> Self {
        Self::from(vec![placement])
    }
}

impl FromIterator<PartMoves> for PartMoves {
    fn from_iter<I: IntoIterator<Item = Self>>(moves: I) -> Self {
        (moves.into_iter()).fold(Self::from(Vec::new()), Self::joined)
    }
}

#[cfg(test)]
mod tests {
    use super::{PartMoves, PartPlacement, ValuePart};

    struct MovesFixture;

    impl MovesFixture {
        const FIRST: usize = 0;
        const SECOND: usize = 1;

        fn taking(position: usize) -> PartMoves {
            PartPlacement::moving(ValuePart::WHOLE.at(position), ValuePart::WHOLE).into()
        }

        fn putting(position: usize) -> PartMoves {
            PartPlacement::moving(ValuePart::WHOLE, ValuePart::WHOLE.at(position)).into()
        }
    }

    #[test]
    fn taking_the_half_that_was_put_gives_the_value_back() {
        let moves = MovesFixture::taking(MovesFixture::FIRST)
            .after(&MovesFixture::putting(MovesFixture::FIRST));
        assert!(moves.change_nothing());
    }

    #[test]
    fn taking_the_other_half_loses_the_value() {
        let moves = MovesFixture::taking(MovesFixture::SECOND)
            .after(&MovesFixture::putting(MovesFixture::FIRST));
        assert!(moves.lose_everything());
    }

    #[test]
    fn joined_moves_keep_every_placement() {
        let moves: PartMoves = [
            MovesFixture::taking(MovesFixture::FIRST),
            MovesFixture::taking(MovesFixture::SECOND),
        ]
        .into_iter()
        .collect();
        assert_eq!(moves.placements().count(), 2);
        assert!(!moves.change_nothing());
    }

    #[test]
    fn spreading_a_value_keeps_it() {
        let moves = PartMoves::spread().after(&MovesFixture::putting(MovesFixture::FIRST));
        assert!(!moves.lose_everything());
    }
}
