use super::layer_placement::LayerPlacement;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ValuePlacement {
    pub layers: LayerPlacement,
    pub part: PartPlacement,
}

impl ValuePlacement {
    pub const UNMOVED: Self = Self {
        layers: LayerPlacement::UNMOVED,
        part: PartPlacement::UNMOVED,
    };

    pub fn moved<'m>(self, moves: &'m PartMoves) -> impl Iterator<Item = Self> + 'm {
        (moves.placements()).filter_map(move |placement| {
            Some(Self {
                part: placement.after(self.part)?,
                ..self
            })
        })
    }

    pub fn is_joined_again_by_a_reader_of(self, whole: Self) -> bool {
        let taken = self.part.taken();
        self.layers.takes_one_layer()
            && !whole.layers.takes_one_layer()
            && taken.behind(whole.part.taken()).is_some()
            && (whole.part.placed(taken).zip(self.part.placed(taken)))
                .is_some_and(|(carried, joined)| carried.behind(joined).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::{LayerPlacement, PartPlacement, ValuePlacement};
    use crate::ownership::loans::value_part::ValuePart;

    struct JoinFixture;

    impl JoinFixture {
        const LEFT: usize = 0;
        const RIGHT: usize = 1;

        fn joined_at_the_left() -> ValuePlacement {
            ValuePlacement {
                layers: LayerPlacement::UNMOVED.outermost().unwrap(),
                part: PartPlacement::gathering(ValuePart::WHOLE.at(Self::LEFT)),
            }
        }

        fn whole_put_at(position: usize) -> ValuePlacement {
            let (taken, put) = (Self::LEFT, position);
            ValuePlacement {
                layers: LayerPlacement::UNMOVED,
                part: PartPlacement::moving(ValuePart::WHOLE.at(taken), ValuePart::WHOLE.at(put)),
            }
        }
    }

    #[test]
    fn a_reader_of_the_whole_joins_what_the_whole_carries_there() {
        let joined = JoinFixture::joined_at_the_left();
        let whole = JoinFixture::whole_put_at(JoinFixture::LEFT);
        assert!(joined.is_joined_again_by_a_reader_of(whole));
        assert!(!whole.is_joined_again_by_a_reader_of(whole));
    }

    #[test]
    fn a_reader_joins_nothing_that_the_whole_carries_to_another_part() {
        let joined = JoinFixture::joined_at_the_left();
        let elsewhere = JoinFixture::whole_put_at(JoinFixture::RIGHT);
        assert!(!joined.is_joined_again_by_a_reader_of(elsewhere));
    }

    #[test]
    fn one_joined_layer_does_not_stand_in_for_another() {
        let joined = JoinFixture::joined_at_the_left();
        assert!(!joined.is_joined_again_by_a_reader_of(joined));
    }

    #[test]
    fn a_carried_part_does_not_stand_in_for_what_its_whole_joins() {
        let joined = ValuePlacement {
            part: PartPlacement::spread(ValuePart::WHOLE, ValuePart::WHOLE),
            ..JoinFixture::joined_at_the_left()
        };
        let left = JoinFixture::whole_put_at(JoinFixture::LEFT);
        assert!(!joined.is_joined_again_by_a_reader_of(left));
    }
}
