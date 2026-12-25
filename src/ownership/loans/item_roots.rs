use rustc_hash::{FxHashMap, FxHashSet};

use super::loan_hold::LoanHold;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::root_moves::RootMoves;
use crate::core::BindingId;

#[derive(Default)]
pub struct ItemRoots {
    lent: RootParts,
    held: RootParts,
    borrowed: FxHashSet<BindingId>,
}

pub struct CallResult<'r>(pub &'r ItemRoots);

type RootParts = FxHashMap<BindingId, Vec<PartPlacement>>;

impl ItemRoots {
    pub fn lend(&mut self, root: BindingId, part: PartPlacement) {
        self.lent.entry(root).or_default().push(part);
    }

    pub fn hold(&mut self, root: BindingId, part: PartPlacement) {
        self.held.entry(root).or_default().push(part);
    }

    pub fn borrow_from(&mut self, root: BindingId) {
        self.borrowed.insert(root);
    }

    pub fn copy_references_out_of(&self, root: BindingId) -> bool {
        self.are_held_from(root) && !self.borrowed.contains(&root)
    }

    pub fn are_held_from(&self, root: BindingId) -> bool {
        self.held.contains_key(&root)
    }

    pub fn parts_held_from(&self, root: BindingId) -> PartMoves {
        Self::parts(&self.held, root)
    }

    fn moves(parts: &RootParts, root: BindingId) -> PartMoves {
        let moved = Self::parts(parts, root);
        if moved.lose_everything() {
            PartPlacement::COMPUTING.into()
        } else {
            moved
        }
    }

    fn parts(parts: &RootParts, root: BindingId) -> PartMoves {
        PartMoves::from(parts.get(&root).cloned().unwrap_or_default())
    }
}

impl RootMoves for ItemRoots {
    fn of_a_loan_on(&self, root: BindingId, _hold: LoanHold) -> PartMoves {
        Self::moves(&self.lent, root)
    }

    fn of_a_value(&self, root: BindingId) -> PartMoves {
        let moves = Self::moves(&self.held, root);
        if moves.change_nothing() {
            moves
        } else {
            moves.joined(PartPlacement::COMPUTING.into())
        }
    }
}

impl RootMoves for CallResult<'_> {
    fn of_a_loan_on(&self, root: BindingId, hold: LoanHold) -> PartMoves {
        let moves = ItemRoots::parts(&self.0.lent, root);
        if moves.lose_everything() && hold == LoanHold::ResultCapture {
            PartMoves::spread()
        } else {
            moves
        }
    }

    fn of_a_value(&self, root: BindingId) -> PartMoves {
        ItemRoots::parts(&self.0.held, root)
    }
}

#[cfg(test)]
mod tests {
    use super::{CallResult, ItemRoots, LoanHold, PartMoves, PartPlacement, RootMoves};
    use crate::core::BindingId;
    use crate::ownership::loans::value_part::ValuePart;

    struct RootsFixture;

    impl RootsFixture {
        fn moves_of_a_value_held_in(part: PartPlacement) -> PartMoves {
            let root = BindingId::from_index(1);
            let mut roots = ItemRoots::default();
            roots.hold(root, part);
            roots.of_a_value(root)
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

    #[test]
    fn a_root_that_a_call_result_does_not_borrow_is_lost_and_an_iterator_computes_with_it() {
        let root = BindingId::from_index(1);
        let roots = ItemRoots::default();
        let result = CallResult(&roots);
        assert!(
            result
                .of_a_loan_on(root, LoanHold::Capture)
                .lose_everything()
        );
        assert!(result.of_a_value(root).lose_everything());
        assert_eq!(
            roots.of_a_loan_on(root, LoanHold::Capture),
            PartPlacement::COMPUTING.into()
        );
    }

    #[test]
    fn a_result_keeps_the_captures_of_a_closure_it_returns() {
        let root = BindingId::from_index(1);
        let roots = ItemRoots::default();
        let kept = CallResult(&roots).of_a_loan_on(root, LoanHold::ResultCapture);
        assert_eq!(kept, PartMoves::spread());
    }
}
