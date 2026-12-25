use std::cmp::Reverse;

use super::borrow_origin::BorrowOrigin;
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::item_roots::ItemRoots;
use super::kept_captures::KeptCaptures;
use super::lent_place::LentPlace;
use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use super::loan_place::RootTie;
use super::loan_table::LoanTable;
use super::part_placement::PartPlacement;
use super::value_part::ValuePart;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct ValueOrigins<'b> {
    loans: &'b LoanTable,
    regions: &'b ValueRegions,
    returned: &'b Holdings,
}

impl<'b> ValueOrigins<'b> {
    pub fn new(loans: &'b LoanTable, regions: &'b ValueRegions, returned: &'b Holdings) -> Self {
        Self {
            loans,
            regions,
            returned,
        }
    }

    pub fn returned_places(&self) -> Vec<LentPlace<'b>> {
        self.regions
            .of_holdings(self.returned)
            .into_iter()
            .filter_map(|loan| self.place(loan))
            .collect()
    }

    pub fn item_roots(&self) -> ItemRoots {
        let mut roots = ItemRoots::default();
        self.hold_what_is_reached(&mut roots);
        self.lend_what_is_returned(&mut roots);
        roots
    }

    fn hold_what_is_reached(&self, roots: &mut ItemRoots) {
        let reached = self.regions.reached_from(self.returned);
        for (root, placement) in &reached {
            let is_joined_again = (reached.iter()).any(|(other, whole)| {
                other == root && placement.is_joined_again_by_a_reader_of(*whole)
            });
            if !is_joined_again {
                roots.hold(*root, placement.part);
            }
            if placement.layers.placed(LoanDepth::TOP).is_some() {
                roots.borrow_from(*root);
            }
        }
    }

    fn lend_what_is_returned(&self, roots: &mut ItemRoots) {
        for held in self.regions.layered(self.returned) {
            if let Some(lent) = self.place(held.loan) {
                let part = PartPlacement::spread(ValuePart::WHOLE, held.part);
                if lent.place().tie() != RootTie::Outlives {
                    roots.lend(lent.root(), part);
                }
                if !roots.are_held_from(lent.root()) {
                    roots.hold(lent.root(), part);
                }
            }
        }
    }

    pub fn of_result(&self) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(self.returned);
        origins.extend(Self::widest_first(self.returned.values()).map(BorrowOrigin::Held));
        origins
    }

    pub fn of_binding(&self, binding: BindingId, kept: KeptCaptures) -> Vec<BorrowOrigin> {
        let mut origins = self.lent(&Holdings::from(HeldValue::of(binding).narrowed(kept)));
        let sources = Self::widest_first(self.regions.sources(binding));
        origins.extend(sources.map(|source| BorrowOrigin::Held(source.narrowed(kept))));
        origins
    }

    fn widest_first(values: impl Iterator<Item = HeldValue>) -> impl Iterator<Item = HeldValue> {
        let mut values: Vec<HeldValue> = values.collect();
        values.sort_by_key(|value| Reverse(value.placement().layers.reach()));
        values.into_iter()
    }

    fn lent(&self, held: &Holdings) -> Vec<BorrowOrigin> {
        self.regions
            .layered(held)
            .filter_map(|held| {
                Some(BorrowOrigin::Lent(
                    self.place(held.loan)?.root(),
                    held.depth,
                ))
            })
            .collect()
    }

    fn place(&self, loan: LoanId) -> Option<LentPlace<'b>> {
        Some(self.loans.loan(loan).lending()?.lent())
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::every_borrow_kept::EveryBorrowKept;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::body_walk::BodyWalk;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::part_placement::PartPlacement;
    use crate::ownership::loans::value_part::ValuePart;
    use crate::ownership::result_ties::ResultTies;

    #[test]
    fn an_item_that_borrows_a_captured_local_is_held_from_the_local() {
        let source = LambdaSource::new(
            "(defn main ()\n  (local name (str \"a\"))\n  (local lend (fn () (ref name)))\n  (println (lend)))",
        );
        let rules = LoanRules::new(
            source.program(),
            ResultTies::new(source.program()),
            EveryBorrowKept,
        );
        let facts = BodyWalk::new(&rules).walk(source.lambda("lend"));
        let name = source.binder("name").binding;
        assert!(facts.origins().item_roots().are_held_from(name));
    }

    #[test]
    fn a_root_carried_whole_does_not_stand_in_for_what_another_root_joins() {
        let source = LambdaSource::new(
            "(defn main ()\n  (local name (str \"a\"))\n  (local items (vec (pair (pair (ref name) 1) (ref name))))\n  (local pick (fn (whole (nested (ref (vec (pair (pair (ref string) i64) (ref string)))))) (if (> 2 1) whole (ref (first (at nested 0))))))\n  (local other (pair (ref name) 1))\n  (println (second (pick (ref other) (ref items)))))",
        );
        let rules = LoanRules::new(
            source.program(),
            ResultTies::new(source.program()),
            EveryBorrowKept,
        );
        let pick = source.lambda("pick");
        let facts = BodyWalk::new(&rules).walk(pick);
        let nested = pick.params[1].binding;
        let of_the_right = PartPlacement::moving(ValuePart::WHOLE, ValuePart::WHOLE.at(1));
        let kept =
            (facts.origins().item_roots().parts_held_from(nested)).after(&of_the_right.into());
        assert!(!kept.lose_everything());
    }
}
