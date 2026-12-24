use super::callback_items::CallbackItems;
use super::changed_holdings::ChangedHoldings;
use super::holdings::{Holdings, LazyItems};
use super::item_source::ItemSource;
use super::kept_captures::KeptCaptures;
use super::layer_changes::LayerChanges;
use super::passed_holdings::{PassedHoldings, PassedParts};
use super::possibly_kept::PossiblyKept;
use super::read_from_a_name::ReadFromAName;
use super::returned::Returned;
use super::returned_from::{PassedPart, ResultHolder, ReturnedFrom, UnnamedLoans};
use crate::types::PositionTie;

pub struct ReturnedHoldings<'c, 'w> {
    items: &'c CallbackItems,
    changes: &'c mut LayerChanges<'w>,
    holder: ResultHolder,
}

impl<'c, 'w> ReturnedHoldings<'c, 'w> {
    pub fn new(
        holder: ResultHolder,
        items: &'c CallbackItems,
        changes: &'c mut LayerChanges<'w>,
    ) -> Self {
        Self {
            items,
            changes,
            holder,
        }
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
        let PassedParts { held, lent, source } = passed.into_parts();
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
        let PassedParts { held, lent, source } = passed.into_parts();
        let collection = held.merged(lent);
        let held_by_items = match self.holder {
            ResultHolder::Iterator => self.held_by_items(collection.clone(), source),
            ResultHolder::Value | ResultHolder::Items => {
                collection.clone().narrowed(KeptCaptures::Nothing)
            }
        };
        let items = self.items.of(&held_by_items, self.changes);
        Holdings::from(LazyItems {
            source: collection,
            items,
        })
    }

    fn held_by_items(&mut self, collection: Holdings, source: ItemSource) -> Holdings {
        let held = collection.narrowed(KeptCaptures::Nothing);
        match source {
            ItemSource::NamedCollection => {
                ChangedHoldings::new(held, self.changes).by(ReadFromAName)
            }
            _ => held,
        }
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
        let held_by_items = self.held_by_items(passed.clone(), source);
        let items = ReturnedFrom {
            holder: ResultHolder::Items,
            ..returned.clone()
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
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::item_reads::ItemReads;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::ownership::loans::passed_holdings::PassedHoldings;
    use crate::ownership::loans::returned::Returned;
    use crate::ownership::loans::returned_from::ResultHolder;
    use crate::types::{PositionTie, TypedSource};

    #[test]
    fn a_result_the_walk_cannot_place_a_loan_in_only_possibly_holds_it() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let shapes = LoanShapes::new(&program);
        let mut changes = LayerChanges::new(&shapes);
        let items = CallbackItems::from(ItemReads::default());
        let passed = PassedHoldings::from(Holdings::from(LoanId::new(0)));
        let held = ReturnedHoldings::new(ResultHolder::Value, &items, &mut changes).through(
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
        let held = ReturnedHoldings::new(ResultHolder::Value, &items, &mut changes).through(
            PositionTie::HeldBeneath,
            passed,
            Returned::Whole,
        );
        assert_eq!(held, stored);
    }
}
