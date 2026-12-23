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
        match tie {
            PositionTie::Lent | PositionTie::LentOutermost | PositionTie::Held => match returned {
                Some(returned) => self.changed(Holdings::from(passed), returned),
                None => Holdings::from(passed),
            },
            PositionTie::HeldBeneath => match returned {
                Some(returned) => self.changed(
                    passed.into_held(),
                    ReturnedFrom {
                        unnamed: UnnamedLoans::KeptBeneath,
                        ..returned
                    },
                ),
                None => passed.beneath(),
            },
            PositionTie::HeldThroughCallbacks => {
                let source = Holdings::from(passed);
                let held_by_items = source.clone().narrowed(KeptCaptures::Nothing);
                let items = self.items.of(&held_by_items, self.changes);
                Holdings::from(LazyItems { source, items })
            }
        }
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
