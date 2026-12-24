use rustc_hash::FxHashMap;

use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use crate::core::BindingId;

#[derive(Default)]
pub struct ItemRoots {
    lent: RootParts,
    held: RootParts,
}

type RootParts = FxHashMap<BindingId, Vec<PartPlacement>>;

impl ItemRoots {
    pub fn lend(&mut self, root: BindingId, part: PartPlacement) {
        self.lent.entry(root).or_default().push(part);
    }

    pub fn hold(&mut self, root: BindingId, part: PartPlacement) {
        self.held.entry(root).or_default().push(part);
    }

    pub fn are_held_from(&self, root: BindingId) -> bool {
        self.held.contains_key(&root)
    }

    pub fn parts_held_from(&self, root: BindingId) -> PartMoves {
        PartMoves::from(self.held.get(&root).cloned().unwrap_or_default())
    }

    pub fn moves_of_a_loan_on(&self, root: BindingId) -> PartMoves {
        Self::moves(&self.lent, root)
    }

    pub fn moves_of_a_value(&self, root: BindingId) -> PartMoves {
        let moves = Self::moves(&self.held, root);
        if moves.change_nothing() {
            moves
        } else {
            moves.joined(PartPlacement::COMPUTING.into())
        }
    }

    fn moves(parts: &RootParts, root: BindingId) -> PartMoves {
        let moved = parts.get(&root).cloned().unwrap_or_default();
        if moved.is_empty() {
            PartMoves::from(vec![PartPlacement::COMPUTING])
        } else {
            PartMoves::from(moved)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ItemRoots, PartMoves, PartPlacement};
    use crate::core::BindingId;
    use crate::ownership::loans::value_part::ValuePart;

    struct RootsFixture;

    impl RootsFixture {
        fn moves_of_a_value_held_in(part: PartPlacement) -> PartMoves {
            let root = BindingId::from_index(1);
            let mut roots = ItemRoots::default();
            roots.hold(root, part);
            roots.moves_of_a_value(root)
        }
    }

    #[test]
    fn a_value_that_is_the_whole_item_stays_where_it_is() {
        let moves = RootsFixture::moves_of_a_value_held_in(PartPlacement::UNMOVED);
        assert_eq!(moves, PartMoves::unchanged());
    }

    #[test]
    fn a_value_in_a_part_of_the_item_also_computes_the_item() {
        let half = PartPlacement::moving(ValuePart::WHOLE, ValuePart::WHOLE.at(0));
        let moves = RootsFixture::moves_of_a_value_held_in(half);
        assert_eq!(moves, vec![half, PartPlacement::COMPUTING].into());
    }
}
