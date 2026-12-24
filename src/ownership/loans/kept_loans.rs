use super::capture_sets::CaptureSets;
use super::certainty::Certainty;
use super::held_through::HeldThrough;
use super::kept_captures::KeptCaptures;
use super::layer_marks::LayerMarks;
use super::loan_id::LoanId;
use super::loan_layer::LoanLayer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeptLoans {
    captures: KeptCaptures,
    of_a_lost_item: bool,
    marks: LayerMarks,
}

impl KeptLoans {
    pub const ALL: Self = Self {
        captures: KeptCaptures::All,
        of_a_lost_item: false,
        marks: LayerMarks::NONE,
    };

    pub fn captures(self) -> KeptCaptures {
        self.captures
    }

    pub fn mark(self, layer: LoanLayer, loan: LoanId) -> LoanLayer {
        let marked = layer & self.marks;
        let is_captured = LayerMarks::from(marked).through == HeldThrough::CallbackCapture;
        if self.of_a_lost_item && (is_captured || loan.lends_a_temporary()) {
            marked & Certainty::InOneOfSeveralParts
        } else {
            marked
        }
    }

    pub fn narrowed(self, kept: KeptCaptures) -> Option<Self> {
        self.marks.until.outlasts(kept).then_some(Self {
            captures: self.captures.narrowed(kept),
            ..self
        })
    }

    pub fn marked(self, marks: LayerMarks) -> Self {
        Self {
            marks: self.marks & marks,
            ..self
        }
    }

    pub fn of_a_lost_item(self) -> Self {
        Self {
            of_a_lost_item: true,
            ..self
        }
    }

    pub fn include(self, layer: LoanLayer, loan: LoanId, captures: &CaptureSets) -> bool {
        LayerMarks::from(layer).until.outlasts(self.captures) && captures.keeps(self.captures, loan)
    }
}

#[cfg(test)]
mod tests {
    use super::KeptLoans;
    use crate::ownership::loans::capture_sets::CaptureSets;
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::held_through::HeldThrough;
    use crate::ownership::loans::held_until::HeldUntil;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_layer::LoanLayer;

    #[test]
    fn a_lost_item_only_possibly_holds_the_loan_of_a_temporary() {
        let of_a_lost_item = KeptLoans::ALL.of_a_lost_item();
        let top = LoanLayer::TOP;
        let in_a_part = top & Certainty::InOneOfSeveralParts;
        let temporary = LoanId::of_temporary(0);
        assert_eq!(KeptLoans::ALL.mark(top, temporary), top);
        assert_eq!(of_a_lost_item.mark(top, temporary), in_a_part);
        assert_eq!(of_a_lost_item.mark(top, LoanId::new(0)), top);
    }

    #[test]
    fn a_lost_item_only_possibly_holds_a_loan_that_a_callback_captured() {
        let captured = HeldThrough::CallbackCapture;
        let top = LoanLayer::TOP;
        let loan = LoanId::new(0);
        let in_a_part = top & captured & Certainty::InOneOfSeveralParts;
        let of_a_lost_item = KeptLoans::ALL.of_a_lost_item();
        assert_eq!(KeptLoans::ALL.mark(top & captured, loan), top & captured);
        assert_eq!(of_a_lost_item.mark(top & captured, loan), in_a_part);
        assert_eq!(
            of_a_lost_item.marked(captured.into()).mark(top, loan),
            in_a_part
        );
    }

    #[test]
    fn a_result_of_read_items_leaves_out_a_loan_held_until_the_items_are_read() {
        let captures = CaptureSets::default();
        let held_until_read = LoanLayer::TOP & HeldUntil::ItemsRead;
        let loan = LoanId::new(0);
        assert!(KeptLoans::ALL.include(held_until_read, loan, &captures));
        let read = KeptLoans::ALL
            .narrowed(KeptCaptures::Nothing)
            .expect("a value held until it is dropped outlasts the read");
        assert!(!read.include(held_until_read, loan, &captures));
        assert!(read.include(LoanLayer::TOP, loan, &captures));
    }

    #[test]
    fn a_value_held_until_the_items_are_read_ends_there() {
        let source = KeptLoans::ALL.marked(HeldUntil::ItemsRead.into());
        assert!(source.narrowed(KeptCaptures::ResultCaptures).is_some());
        assert_eq!(source.narrowed(KeptCaptures::Nothing), None);
    }
}
