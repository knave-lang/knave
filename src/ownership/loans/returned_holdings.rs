use super::callback_items::CallbackItems;
use super::changed_holdings::ChangedHoldings;
use super::holdings::{Holdings, LazyItems};
use super::kept_captures::KeptCaptures;
use super::layer_changes::LayerChanges;
use super::passed_holdings::PassedHoldings;
use super::returned::Returned;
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
        returned: Returned<'w>,
    ) -> Holdings {
        if tie == PositionTie::HeldThroughCallbacks {
            return self.through_callbacks(passed);
        }
        match returned {
            Returned::Whole => Self::whole(tie, passed),
            Returned::CopiedItems => Self::copied_items(passed),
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

    fn copied_items(passed: PassedHoldings) -> Holdings {
        let items = passed.beneath().narrowed(KeptCaptures::Nothing);
        Holdings::from(LazyItems {
            source: Holdings::from(passed),
            items,
        })
    }

    fn declared(
        &mut self,
        tie: PositionTie,
        passed: PassedHoldings,
        returned: ReturnedFrom<'w>,
    ) -> Holdings {
        if tie == PositionTie::HeldBeneath {
            let beneath = ReturnedFrom {
                unnamed: UnnamedLoans::KeptBeneath,
                ..returned
            };
            self.changed(passed.into_held(), beneath)
        } else {
            self.changed(Holdings::from(passed), returned)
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
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::passed_holdings::PassedHoldings;
    use crate::ownership::loans::returned::Returned;
    use crate::types::{PositionTie, TypedSource};

    #[test]
    fn a_copied_iteration_holds_the_borrow_until_an_item_is_read() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let mut changes = LayerChanges::new(&shapes);
        let items = CallbackItems::from(ItemReads::default());
        let stored = Holdings::from(LoanId::new(0));
        let borrow = Holdings::from(LoanId::new(1));
        let passed = PassedHoldings::lending(stored.within(), borrow);
        let iterator = ReturnedHoldings::new(&items, &mut changes).through(
            PositionTie::Lent,
            passed,
            Returned::CopiedItems,
        );
        let read = iterator.clone().narrowed(KeptCaptures::Nothing);
        assert!(iterator.loans().any(|(_, loan)| loan == LoanId::new(1)));
        assert!(read.loans().all(|(_, loan)| loan == LoanId::new(0)));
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
