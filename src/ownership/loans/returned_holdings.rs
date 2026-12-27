use super::callback_items::CallbackItems;
use super::holdings::{ChangedHoldings, Holdings, HoldingsMarker};
use super::item_source::ItemSource;
use super::items_from::ItemsFrom;
use super::kept_captures::KeptCaptures;
use super::layer_changes::LayerChanges;
use super::passed_holdings::PassedHoldings;
use super::possibly_kept::PossiblyKept;
use super::result_holder::ResultHolder;
use super::returned::Returned;
use super::returned_from::{PassedPart, ReturnedFrom, UnnamedLoans};
use super::separated_holdings::SeparatedHoldings;
use crate::types::PositionTie;

pub struct ReturnedHoldings<'c, 'w> {
    items: &'c CallbackItems,
    changes: &'c mut LayerChanges<'w>,
}

impl<'c, 'w> ReturnedHoldings<'c, 'w> {
    pub fn new(items: &'c CallbackItems, changes: &'c mut LayerChanges<'w>) -> Self {
        Self { items, changes }
    }

    pub fn through(
        &mut self,
        tie: PositionTie,
        passed: PassedHoldings,
        returned: Returned<'w>,
    ) -> Holdings {
        if tie == PositionTie::HeldThroughCallbacks {
            return self.through_callbacks(passed);
        }
        match returned {
            Returned::Whole => Self::whole(tie, passed),
            Returned::Possible => self.possible(tie, passed),
            Returned::Declared(returned) => self.declared(tie, passed, returned),
        }
    }

    fn whole(tie: PositionTie, passed: PassedHoldings) -> Holdings {
        if tie == PositionTie::HeldBeneath {
            passed.beneath()
        } else {
            Holdings::from(passed)
        }
    }

    fn possible(&mut self, tie: PositionTie, passed: PassedHoldings) -> Holdings {
        ChangedHoldings::new(Self::whole(tie, passed), self.changes).by(PossiblyKept)
    }

    fn declared(
        &mut self,
        tie: PositionTie,
        passed: PassedHoldings,
        returned: ReturnedFrom<'w>,
    ) -> Holdings {
        let SeparatedHoldings { held, lent, source } = passed.separated();
        if tie == PositionTie::HeldBeneath {
            let beneath = ReturnedFrom {
                unnamed: UnnamedLoans::KeptBeneath,
                ..returned
            };
            self.changed(held, source, beneath)
        } else {
            let returned_loan = ReturnedFrom {
                passed: PassedPart::Lent,
                ..returned.clone()
            };
            let held = self.changed(held, source, returned);
            held.merged(self.changed(lent, source, returned_loan))
        }
    }

    fn through_callbacks(&mut self, passed: PassedHoldings) -> Holdings {
        let source = Holdings::from(passed);
        let held_by_items = source.clone().narrowed(KeptCaptures::Nothing);
        let items = self.items.of(&held_by_items, self.changes);
        HoldingsMarker::from(source)
            .mark_held_until_read()
            .merged(items)
    }

    fn changed(
        &mut self,
        passed: Holdings,
        source: ItemSource,
        returned: ReturnedFrom<'w>,
    ) -> Holdings {
        if passed == Holdings::default() {
            return passed;
        }
        match returned.holder {
            ResultHolder::Iterator => self.iterated(passed, source, returned),
            ResultHolder::Value | ResultHolder::Items => self.moved(passed, returned),
        }
    }

    fn iterated(
        &mut self,
        passed: Holdings,
        source: ItemSource,
        returned: ReturnedFrom<'w>,
    ) -> Holdings {
        let held_by_items = passed.clone().narrowed(KeptCaptures::Nothing);
        let returned_items = ReturnedFrom {
            holder: ResultHolder::Items,
            ..returned.clone()
        };
        let items = self.moved(held_by_items, returned_items);
        let held = HoldingsMarker::from(self.moved(passed, returned)).mark_held_until_read();
        held.merged(self.read_from(source, items))
    }

    fn read_from(&mut self, source: ItemSource, items: Holdings) -> Holdings {
        ChangedHoldings::new(items, self.changes).by(ItemsFrom { source })
    }

    fn moved(&mut self, passed: Holdings, returned: ReturnedFrom<'w>) -> Holdings {
        ChangedHoldings::new(passed, self.changes).by(returned)
    }
}

#[cfg(test)]
mod tests {
    use super::ReturnedHoldings;
    use crate::ownership::loans::callback_items::CallbackItems;
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::item_reads::ItemReads;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::passed_holdings::PassedHoldings;
    use crate::ownership::loans::returned::Returned;
    use crate::types::{PositionTie, TypedSource};

    #[test]
    fn a_result_the_walk_cannot_place_a_loan_in_only_possibly_holds_it() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let mut changes = LayerChanges::new(&shapes);
        let items = CallbackItems::from(ItemReads::default());
        let passed = PassedHoldings::from(Holdings::from(LoanId::new(0)));
        let held = ReturnedHoldings::new(&items, &mut changes).through(
            PositionTie::Lent,
            passed,
            Returned::Possible,
        );
        let possible = LoanLayer::TOP & Certainty::Possible;
        assert!(held.loans().eq([(possible, LoanId::new(0))]));
    }

    #[test]
    fn an_undeclared_result_taken_from_beneath_a_borrow_leaves_the_loan_of_the_borrow() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let mut changes = LayerChanges::new(&shapes);
        let items = CallbackItems::from(ItemReads::default());
        let stored = Holdings::from(LoanId::new(0));
        let borrow = Holdings::from(LoanId::new(1));
        let passed = PassedHoldings::lending(stored.clone().within(), borrow);
        let held = ReturnedHoldings::new(&items, &mut changes).through(
            PositionTie::HeldBeneath,
            passed,
            Returned::Whole,
        );
        assert_eq!(held, stored);
    }
}
