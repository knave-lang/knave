use super::body_facts::BodyFacts;
use super::changed_holdings::ChangedHoldings;
use super::followed_calls::FollowedCalls;
use super::holdings::{Holdings, LentByPlaces};
use super::item_moves::ItemMoves;
use super::layer_changes::LayerChanges;
use super::lender::Lender;
use super::loan_depth::LoanDepth;
use super::recorded_loan::RecordedLoan;

#[derive(Default)]
pub struct ItemReads {
    moves: ItemMoves,
    any_of_a_place: bool,
}

impl ItemReads {
    pub fn probes(lender: &mut Lender<'_, '_>) -> Holdings {
        (0..LoanDepth::LAYERS)
            .map(|depth| {
                let probe = lender.lend_probe(LoanDepth::at(depth));
                (0..depth).fold(Holdings::from(probe), |held, _| held.within())
            })
            .fold(Holdings::default(), Holdings::merged)
    }

    pub fn of_probes(callback: &BodyFacts<'_>, calls: &FollowedCalls) -> Self {
        Self {
            moves: callback
                .escapes()
                .into_iter()
                .filter_map(|(layer, loan)| match loan {
                    RecordedLoan::Probe(probed) => Some((*probed, layer.depths())),
                    RecordedLoan::Place(_) | RecordedLoan::Temporary(_) => None,
                })
                .flat_map(|(probed, reached)| reached.depths().map(move |depth| (probed, depth)))
                .collect(),
            any_of_a_place: calls.may_lose_the_item(),
        }
    }

    pub fn whole() -> Self {
        Self {
            moves: ItemMoves::in_place(),
            ..Self::default()
        }
    }

    pub fn beneath(self, layers: isize) -> Self {
        Self {
            moves: self.moves.beneath(layers),
            ..self
        }
    }

    pub fn merged(self, other: Self) -> Self {
        Self {
            moves: self.moves.merged(other.moves),
            any_of_a_place: self.any_of_a_place || other.any_of_a_place,
        }
    }

    pub fn of(&self, item: &Holdings, changes: &mut LayerChanges<'_>) -> Holdings {
        let read = ChangedHoldings::new(item.clone(), changes).by(self.moves.clone());
        if self.any_of_a_place {
            read.merged(Holdings::from(LentByPlaces { held: item.clone() }))
        } else {
            read
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ItemReads;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::types::TypedSource;

    struct ReadsFixture;

    impl ReadsFixture {
        fn contents() -> Holdings {
            Holdings::from(LoanId::new(1))
        }

        fn item() -> Holdings {
            Self::contents()
                .within()
                .merged(Holdings::from(LoanId::new(2)))
        }

        fn read_by(reads: &ItemReads) -> Holdings {
            let program = TypedSource::expand("(defn main () (println 1))").typed();
            let shapes = LoanShapes::new(&program);
            reads.of(&Self::item(), &mut LayerChanges::new(&shapes))
        }
    }

    #[test]
    fn a_callback_that_reads_nothing_of_its_item_holds_nothing_of_it() {
        let held = ReadsFixture::read_by(&ItemReads::default());
        assert_eq!(held, Holdings::default());
    }

    #[test]
    fn a_callback_that_reads_beneath_its_item_holds_only_what_the_item_holds() {
        let beneath = ItemReads::whole().beneath(1);
        assert_eq!(ReadsFixture::read_by(&beneath), ReadsFixture::contents());
    }

    #[test]
    fn merged_reads_hold_what_either_callback_holds() {
        let either = ItemReads::whole().merged(ItemReads::whole().beneath(1));
        assert_eq!(
            ReadsFixture::read_by(&either),
            ReadsFixture::item().merged(ReadsFixture::contents())
        );
    }
}
