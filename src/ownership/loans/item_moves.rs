use std::collections::BTreeSet;

use super::certainty::Certainty;
use super::depth_set::DepthSet;
use super::layer_change::LayerChange;
use super::layer_marks::LayerMarks;
use super::loan_depth::LoanDepth;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemMove {
    pub from: LoanDepth,
    pub to: LoanDepth,
    pub certainty: Certainty,
}

#[derive(Clone, Default)]
pub struct ItemMoves {
    moves: BTreeSet<ItemMove>,
}

impl ItemMoves {
    pub fn in_place() -> Self {
        let every_depth = DepthSet::at_or_beneath(LoanDepth::TOP);
        every_depth
            .depths()
            .map(|depth| ItemMove {
                from: depth,
                to: depth,
                certainty: Certainty::Certain,
            })
            .collect()
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.moves.extend(other.moves);
        self
    }

    pub fn beneath(self, layers: isize) -> Self {
        self.moves
            .into_iter()
            .filter_map(|item| {
                let to = item.to.shifted(-layers)?;
                Some(ItemMove { to, ..item })
            })
            .collect()
    }

    fn reached_from(&self, depths: DepthSet, certainty: Certainty) -> DepthSet {
        self.moves
            .iter()
            .filter(|item| item.certainty == certainty && depths.contains(item.from))
            .map(|item| DepthSet::from(item.to))
            .fold(DepthSet::default(), DepthSet::union)
    }
}

impl FromIterator<ItemMove> for ItemMoves {
    fn from_iter<I: IntoIterator<Item = ItemMove>>(moves: I) -> Self {
        Self {
            moves: moves.into_iter().collect(),
        }
    }
}

impl LayerChange for ItemMoves {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let source = LayerMarks::from(layer).source.through_a_callback();
        Certainty::EVERY
            .into_iter()
            .flat_map(|certainty| {
                let reached = self.reached_from(layer.depths(), certainty);
                let layers = reached.depths().map(LoanLayer::from);
                layers.map(move |layer| layer & certainty & source)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{ItemMove, ItemMoves};
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::layer_change::LayerChange;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::types::TypedSource;

    struct MovesFixture;

    impl MovesFixture {
        fn moved(from: LoanDepth) -> Vec<LoanLayer> {
            let program = TypedSource::expand("(defn main () (println 1))").typed();
            let to = LoanDepth::TOP;
            let moves = ItemMoves::from_iter([
                ItemMove {
                    from: LoanDepth::TOP,
                    to,
                    certainty: Certainty::Certain,
                },
                ItemMove {
                    from: LoanDepth::at(1),
                    to,
                    certainty: Certainty::Possible,
                },
            ]);
            moves.change(LoanLayer::from(from), &LoanShapes::new(&program))
        }
    }

    #[test]
    fn a_loan_keeps_the_certainty_of_the_move_from_its_layer() {
        let top = LoanLayer::TOP;
        assert_eq!(MovesFixture::moved(LoanDepth::TOP), [top]);
        assert_eq!(
            MovesFixture::moved(LoanDepth::at(1)),
            [top & Certainty::Possible]
        );
        assert_eq!(MovesFixture::moved(LoanDepth::at(2)), []);
    }
}
