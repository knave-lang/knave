use super::held_loan::HeldLoan;
use super::layer_placement::LayerPlacement;
use super::part_placement::PartPlacement;
use super::value_part::ValuePart;
use super::value_placement::ValuePlacement;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TakenLoans {
    layers: LayerPlacement,
    part: ValuePart,
}

impl TakenLoans {
    pub const ALL: Self = Self {
        layers: LayerPlacement::UNMOVED,
        part: ValuePart::WHOLE,
    };

    pub fn include(self, held: HeldLoan) -> bool {
        self.layers.placed(held.depth).is_some()
            && PartPlacement::moving(self.part, ValuePart::WHOLE)
                .placed(held.part)
                .is_some()
    }
}

impl From<ValuePlacement> for TakenLoans {
    fn from(placement: ValuePlacement) -> Self {
        Self {
            layers: placement.layers,
            part: placement.part.taken(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{HeldLoan, LayerPlacement, TakenLoans, ValuePart, ValuePlacement};
    use crate::ownership::loans::loan_id::LoanId;

    #[test]
    fn a_use_of_the_referent_takes_no_loan_of_the_outermost_borrow() {
        let outermost = HeldLoan::from(LoanId::new(0));
        let within = outermost.shifted(1).expect("the loan has a deeper layer");
        let layers = LayerPlacement::UNMOVED
            .referent()
            .expect("a borrow has a referent");
        let taken = TakenLoans::from(ValuePlacement {
            layers,
            ..ValuePlacement::UNMOVED
        });
        assert!(!taken.include(outermost));
        assert!(taken.include(within));
        assert!(TakenLoans::ALL.include(outermost));
    }

    #[test]
    fn a_use_of_one_half_takes_no_loan_of_the_other() {
        let [left, right] = [0, 1].map(|half| ValuePart::WHOLE.at(half));
        let taken = TakenLoans {
            part: left,
            ..TakenLoans::ALL
        };
        let held_by_the_right = HeldLoan {
            part: right,
            ..HeldLoan::from(LoanId::new(0))
        };
        assert!(!taken.include(held_by_the_right));
    }
}
