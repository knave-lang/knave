use super::Holdings;
use crate::ownership::loans::certainty::Certainty;
use crate::ownership::loans::held_through::HeldThrough;
use crate::ownership::loans::held_until::HeldUntil;
use crate::ownership::loans::item_owner::ItemOwner;
use crate::ownership::loans::item_source::ItemSource;
use crate::ownership::loans::kept_loans::KeptLoans;
use crate::ownership::loans::layer_marks::LayerMarks;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::loan_layer::LoanLayer;
use crate::ownership::loans::outer_reference::OuterReference;

pub struct HoldingsMarker {
    held: Holdings,
}

impl HoldingsMarker {
    pub fn mark_possible(self) -> Holdings {
        self.mark(Certainty::Possible)
    }

    pub fn mark_held_until_read(self) -> Holdings {
        self.mark(HeldUntil::ItemsRead)
    }

    pub fn mark_captured_by_a_callback(self) -> Holdings {
        self.mark(LayerMarks::from(HeldThrough::CallbackCapture) & ItemSource::Capture.into())
    }

    pub fn mark_behind_a_copied_reference(self) -> Holdings {
        self.mark(OuterReference::CopiedAway)
    }

    pub fn mark_borrowed_from(self, owner: ItemOwner) -> Holdings {
        self.mark(owner.when_borrowed())
    }

    pub fn mark_of_a_lost_item(self) -> Holdings {
        let lost = KeptLoans::ALL.of_a_lost_item();
        self.mark_each(
            |layer, loan| lost.mark(layer, loan),
            KeptLoans::of_a_lost_item,
        )
    }

    fn mark(self, marks: impl Into<LayerMarks>) -> Holdings {
        let marks = marks.into();
        self.mark_each(|layer, _| layer & marks, |kept| kept.marked(marks))
    }

    fn mark_each(
        self,
        mark_loan: impl Fn(LoanLayer, LoanId) -> LoanLayer,
        mark_kept: impl Fn(KeptLoans) -> KeptLoans,
    ) -> Holdings {
        let Self { held } = self;
        Holdings {
            loans: held
                .loans()
                .map(|(layer, loan)| (mark_loan(layer, loan), loan))
                .collect(),
            values: held
                .values()
                .map(|value| value.keeping(mark_kept(value.kept())))
                .collect(),
            captures: held.captures,
        }
    }
}

impl From<Holdings> for HoldingsMarker {
    fn from(held: Holdings) -> Self {
        Self { held }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::HoldingsMarker;
    use crate::core::BindingId;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;

    #[test]
    fn a_read_result_holds_what_the_items_hold_and_nothing_else_of_the_source() {
        let read = LoanId::new(1);
        let left = LoanId::new(2);
        let source = BindingId::from_index(3);
        let iterator = HoldingsMarker::from(
            Holdings::from(read)
                .merged(Holdings::from(left))
                .merged(Holdings::from(HeldValue::of(source))),
        )
        .mark_held_until_read()
        .merged(Holdings::from(read));
        let held_by =
            |held: &Holdings| -> BTreeSet<LoanId> { held.loans().map(|(_, loan)| loan).collect() };
        assert_eq!(held_by(&iterator), BTreeSet::from([read, left]));
        assert_eq!(iterator.values().count(), 1);
        assert_eq!(
            iterator.narrowed(KeptCaptures::Nothing),
            Holdings::from(read)
        );
    }
}
