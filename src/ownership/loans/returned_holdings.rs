use super::callback_items::CallbackItems;
use super::changed_holdings::ChangedHoldings;
use super::holdings::{Holdings, LazyItems};
use super::kept_captures::KeptCaptures;
use super::layer_changes::LayerChanges;
use super::passed_holdings::PassedHoldings;
use super::returned_from::{ResultHolder, ReturnedFrom, UnnamedLoans};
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
        returned: Option<ReturnedFrom<'w>>,
    ) -> Holdings {
        match (tie, returned) {
            (PositionTie::HeldThroughCallbacks, _) => self.through_callbacks(passed),
            (PositionTie::HeldBeneath, Some(returned)) => self.changed(
                passed.into_held(),
                ReturnedFrom {
                    unnamed: UnnamedLoans::KeptBeneath,
                    ..returned
                },
            ),
            (PositionTie::HeldBeneath, None) => passed.beneath(),
            (
                PositionTie::Lent | PositionTie::LentOutermost | PositionTie::Held,
                Some(returned),
            ) => self.changed(Holdings::from(passed), returned),
            (PositionTie::Lent | PositionTie::LentOutermost | PositionTie::Held, None) => {
                Holdings::from(passed)
            }
        }
    }

    fn through_callbacks(&mut self, passed: PassedHoldings) -> Holdings {
        let source = Holdings::from(passed);
        let held_by_items = source.clone().narrowed(KeptCaptures::Nothing);
        let items = self.items.of(&held_by_items, self.changes);
        Holdings::from(LazyItems { source, items })
    }

    fn changed(&mut self, passed: Holdings, returned: ReturnedFrom<'w>) -> Holdings {
        match returned.holder {
            ResultHolder::Iterator => self.iterated(passed, returned),
            ResultHolder::Value | ResultHolder::Items => self.moved(passed, returned),
        }
    }

    fn iterated(&mut self, passed: Holdings, returned: ReturnedFrom<'w>) -> Holdings {
        let held_by_items = passed.clone().narrowed(KeptCaptures::Nothing);
        let items = ReturnedFrom {
            holder: ResultHolder::Items,
            ..returned
        };
        Holdings::from(LazyItems {
            source: self.moved(passed, returned),
            items: self.moved(held_by_items, items),
        })
    }

    fn moved(&mut self, passed: Holdings, returned: ReturnedFrom<'w>) -> Holdings {
        ChangedHoldings::new(passed, self.changes).by(returned)
    }
}

#[cfg(test)]
mod tests {
    use super::ReturnedHoldings;
    use crate::ownership::loans::callback_items::CallbackItems;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::item_reads::ItemReads;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::passed_holdings::PassedHoldings;
    use crate::types::{PositionTie, TypedSource};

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
            None,
        );
        assert_eq!(held, stored);
    }
}
