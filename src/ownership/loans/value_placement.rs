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
            && (whole.part.placed(taken).zip(self.part.placed(taken)))
                .is_some_and(|(carried, joined)| carried.behind(joined).is_some())
    }
}
