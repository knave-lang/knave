use std::collections::BTreeSet;

use super::depth_set::DepthSet;
use super::layer_change::LayerChange;
use super::loan_depth::LoanDepth;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

#[derive(Clone, Default)]
pub struct ItemMoves {
    moves: BTreeSet<(LoanDepth, LoanDepth)>,
}

impl ItemMoves {
    pub fn in_place() -> Self {
        let every_depth = DepthSet::at_or_beneath(LoanDepth::TOP);
        every_depth.depths().map(|depth| (depth, depth)).collect()
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.moves.extend(other.moves);
        self
    }

    pub fn beneath(self, layers: isize) -> Self {
        self.moves
            .into_iter()
            .filter_map(|(from, to)| Some((from, to.shifted(-layers)?)))
            .collect()
    }

    fn reached_from(&self, depth: LoanDepth) -> DepthSet {
        self.moves
            .iter()
            .filter(|(from, _)| *from == depth)
            .map(|(_, to)| DepthSet::from(*to))
            .fold(DepthSet::default(), DepthSet::union)
    }
}

impl FromIterator<(LoanDepth, LoanDepth)> for ItemMoves {
    fn from_iter<I: IntoIterator<Item = (LoanDepth, LoanDepth)>>(moves: I) -> Self {
        Self {
            moves: moves.into_iter().collect(),
        }
    }
}

impl LayerChange for ItemMoves {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let moved = layer
            .depths()
            .depths()
            .map(|depth| self.reached_from(depth))
            .fold(DepthSet::default(), DepthSet::union);
        moved.depths().map(LoanLayer::from).collect()
    }
}
