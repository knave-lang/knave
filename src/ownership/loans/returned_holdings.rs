use super::changed_holdings::ChangedHoldings;
use super::holdings::{Holdings, LazyItems};
use super::item_reads::ItemReads;
use super::layer_changes::LayerChanges;
use super::passed_holdings::PassedHoldings;
use super::returned_from::{ReturnedFrom, UnnamedLoans};
use crate::types::PositionTie;

pub struct ReturnedHoldings<'c, 'w> {
    items: &'c ItemReads,
    changes: &'c mut LayerChanges<'w>,
}

impl<'c, 'w> ReturnedHoldings<'c, 'w> {
    pub fn new(items: &'c ItemReads, changes: &'c mut LayerChanges<'w>) -> Self {
        Self { items, changes }
    }

    pub fn through(
        &mut self,
        tie: PositionTie,
        passed: PassedHoldings,
        returned: Option<ReturnedFrom<'w>>,
    ) -> Holdings {
        match tie {
            PositionTie::Lent | PositionTie::Held => match returned {
                Some(returned) => self.changed(passed.all(), returned),
                None => passed.all(),
            },
            PositionTie::HeldBeneath => match returned {
                Some(returned) => self.changed(
                    passed.held().clone(),
                    ReturnedFrom {
                        unnamed: UnnamedLoans::KeptBeneath,
                        ..returned
                    },
                ),
                None => passed.held().referent(),
            },
            PositionTie::HeldThroughCallbacks => {
                let source = passed.all();
                let items = self.items.of(&source, self.changes);
                Holdings::from(LazyItems { source, items })
            }
        }
    }

    fn changed(&mut self, passed: Holdings, returned: ReturnedFrom<'w>) -> Holdings {
        ChangedHoldings::new(passed, self.changes).by(returned)
    }
}
