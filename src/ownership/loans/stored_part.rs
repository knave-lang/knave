use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;

#[derive(Clone, Copy)]
pub enum StoredPart {
    Whole,
    ItemsWithin(CrossedLayers),
}

impl StoredPart {
    pub fn taken_from(self, held: Holdings) -> Holdings {
        match self {
            Self::Whole => held,
            Self::ItemsWithin(layers) => layers.dropped_from(held.narrowed(KeptCaptures::Nothing)),
        }
    }
}
