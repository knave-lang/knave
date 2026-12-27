use super::captured_place::CapturedPlace;
use super::captured_reads::CapturedReads;
use super::followed_calls::FollowedCalls;
use super::holdings::{ChangedHoldings, Holdings, HoldingsMarker};
use super::item_move::ItemMove;
use super::item_moves::ItemMoves;
use super::layer_changes::LayerChanges;
use super::layer_marks::LayerMarks;
use super::loan_depth::LoanDepth;
use super::probed_value::ProbedValue;
use super::recorded_loan::RecordedLoan;
use super::value_origins::ValueOrigins;

#[derive(Clone, Copy)]
struct EscapedLayer {
    depth: LoanDepth,
    marks: LayerMarks,
}

#[derive(Clone, Default)]
pub struct ItemReads {
    moves: ItemMoves,
    captured: CapturedReads,
    may_lose_the_item: bool,
}

impl ItemReads {
    pub fn of_probes(callback: &ValueOrigins<'_>, calls: &FollowedCalls) -> Self {
        callback
            .escapes()
            .into_iter()
            .filter(|(layer, _)| LayerMarks::from(*layer).place_the_loan())
            .flat_map(|(layer, loan)| {
                let marks = LayerMarks::from(layer).of_a_moved_item();
                let depths = layer.depths().depths();
                depths.map(move |depth| (EscapedLayer { depth, marks }, loan))
            })
            .map(|(escaped, loan)| Self::of_escaped(loan, escaped, callback))
            .fold(
                Self {
                    may_lose_the_item: calls.may_lose_the_item(),
                    ..Self::default()
                },
                Self::merged,
            )
    }

    fn of_escaped(
        loan: &RecordedLoan<'_>,
        escaped: EscapedLayer,
        callback: &ValueOrigins<'_>,
    ) -> Self {
        match loan {
            RecordedLoan::Probe(probed) => {
                let moved = ItemMove {
                    from: probed.depth,
                    to: escaped.depth,
                    marks: escaped.marks,
                };
                Self::of_probed(probed.value, ItemMoves::from_iter([moved]))
            }
            RecordedLoan::Place(loan) if callback.captures(loan.lending().lent().root()) => {
                Self::capturing(CapturedReads::of_place(CapturedPlace {
                    lending: loan.lending().clone(),
                    depth: escaped.depth,
                }))
            }
            RecordedLoan::Place(_) | RecordedLoan::Temporary(_) => Self::default(),
        }
    }

    fn of_probed(value: ProbedValue, moves: ItemMoves) -> Self {
        match value {
            ProbedValue::Item => Self {
                moves,
                ..Self::default()
            },
            ProbedValue::Capture(captured) => {
                Self::capturing(CapturedReads::of_value(captured, moves))
            }
        }
    }

    fn capturing(captured: CapturedReads) -> Self {
        Self {
            captured,
            ..Self::default()
        }
    }

    pub fn captured(&self) -> &CapturedReads {
        &self.captured
    }

    pub fn whole() -> Self {
        Self {
            moves: ItemMoves::in_place(),
            ..Self::default()
        }
    }

    pub fn merged(self, other: Self) -> Self {
        Self {
            moves: self.moves.merged(other.moves),
            captured: self.captured.merged(other.captured),
            may_lose_the_item: self.may_lose_the_item || other.may_lose_the_item,
        }
    }

    pub fn of(&self, item: &Holdings, changes: &mut LayerChanges<'_>) -> Holdings {
        let read = ChangedHoldings::new(item.clone(), changes).by(self.moves.clone());
        if self.may_lose_the_item {
            read.merged(HoldingsMarker::from(item.clone()).mark_of_a_lost_item())
        } else {
            read
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ItemReads;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::item_move::ItemMove;
    use crate::ownership::loans::item_moves::ItemMoves;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::layer_marks::LayerMarks;
    use crate::ownership::loans::loan_depth::LoanDepth;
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

        fn beneath() -> ItemReads {
            let moved = ItemMove {
                from: LoanDepth::at(1),
                to: LoanDepth::TOP,
                marks: LayerMarks::NONE,
            };
            ItemReads {
                moves: ItemMoves::from_iter([moved]),
                ..ItemReads::default()
            }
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
        let beneath = ReadsFixture::beneath();
        assert_eq!(ReadsFixture::read_by(&beneath), ReadsFixture::contents());
    }

    #[test]
    fn merged_reads_hold_what_either_callback_holds() {
        let either = ItemReads::whole().merged(ReadsFixture::beneath());
        assert_eq!(
            ReadsFixture::read_by(&either),
            ReadsFixture::item().merged(ReadsFixture::contents())
        );
    }
}
