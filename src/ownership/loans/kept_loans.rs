use super::capture_sets::CaptureSets;
use super::held_through::HeldThrough;
use super::kept_captures::KeptCaptures;
use super::layer_marks::LayerMarks;
use super::loan_id::LoanId;
use super::loan_layer::LoanLayer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeptLoans {
    captures: KeptCaptures,
    only_of_places: bool,
    marks: LayerMarks,
}

impl KeptLoans {
    pub const ALL: Self = Self {
        captures: KeptCaptures::All,
        only_of_places: false,
        marks: LayerMarks::NONE,
    };

    pub fn captures(self) -> KeptCaptures {
        self.captures
    }

    pub fn marks(self) -> LayerMarks {
        self.marks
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

    pub fn of_places(self) -> Self {
        Self {
            only_of_places: true,
            ..self
        }
    }

    pub fn include(self, layer: LoanLayer, loan: LoanId, captures: &CaptureSets) -> bool {
        LayerMarks::from(layer).until.outlasts(self.captures)
            && captures.keeps(self.captures, loan)
            && !self.leave_out(layer, loan)
    }

    fn leave_out(self, layer: LoanLayer, loan: LoanId) -> bool {
        let through = LayerMarks::from(layer & self.marks).through;
        self.only_of_places && (loan.lends_a_temporary() || through == HeldThrough::CallbackCapture)
    }
}

#[cfg(test)]
mod tests {
    use super::KeptLoans;
    use crate::ownership::loans::capture_sets::CaptureSets;
    use crate::ownership::loans::held_through::HeldThrough;
    use crate::ownership::loans::held_until::HeldUntil;
    use crate::ownership::loans::kept_captures::KeptCaptures;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_layer::LoanLayer;

    #[test]
    fn loans_kept_of_places_leave_out_the_loan_of_a_temporary() {
        let of_places = KeptLoans::ALL.of_places();
        let captures = CaptureSets::default();
        let top = LoanLayer::TOP;
        assert!(of_places.include(top, LoanId::new(0), &captures));
        assert!(!of_places.include(top, LoanId::of_temporary(0), &captures));
    }

    #[test]
    fn loans_kept_of_places_leave_out_a_loan_that_a_callback_captured() {
        let captured = HeldThrough::CallbackCapture;
        let captures = CaptureSets::default();
        let place = LoanId::new(0);
        let top = LoanLayer::TOP;
        assert!(KeptLoans::ALL.include(top & captured, place, &captures));
        let of_places = KeptLoans::ALL.of_places();
        assert!(!of_places.include(top & captured, place, &captures));
        assert!(
            !of_places
                .marked(captured.into())
                .include(top, place, &captures)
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
