use super::holdings::Holdings;
use super::lender::Lender;
use super::lending::Lending;
use super::loan::Loan;
use super::loan_depth::LoanDepth;
use super::point_id::PointId;
use super::recorded_loan::RecordedLoan;

#[derive(Clone, PartialEq, Eq)]
pub struct CapturedPlace {
    lending: Lending,
    depth: LoanDepth,
}

impl CapturedPlace {
    pub fn new(lending: Lending, depth: LoanDepth) -> Self {
        Self { lending, depth }
    }

    pub fn held(&self, point: PointId, lender: &mut Lender<'_, '_>) -> Holdings {
        let held = lender.hold(RecordedLoan::Place(Loan::new(self.lending.clone(), point)));
        (0..self.depth.index()).fold(held, |held, _| held.within())
    }
}

#[cfg(test)]
mod tests {
    use super::CapturedPlace;
    use crate::core::ReferenceKind;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::lender::Lender;
    use crate::ownership::loans::lending::Lending;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_kind::LoanKind;
    use crate::ownership::loans::loan_place::LoanPlace;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::point_id::PointId;

    #[test]
    fn a_captured_place_is_held_at_the_layer_where_the_callback_returns_it() {
        let source =
            LambdaSource::new("(defn main ()\n  (local n 1)\n  (local m n)\n  (println m))");
        let read = source.bound("m");
        let captured = CapturedPlace::new(
            Lending::new(
                LoanPlace::of(read).expect("a local is a place"),
                <dyn LoanKind>::of(ReferenceKind::Shared),
                read.span,
            ),
            LoanDepth::at(1),
        );
        let mut graph = ControlFlowGraph::default();
        let mut loans = LoanTable::default();
        let mut lender = Lender::new(&mut graph, &mut loans, PointId::ENTRY);
        assert_eq!(
            captured.held(PointId::ENTRY, &mut lender),
            Holdings::from(LoanId::new(0)).within()
        );
    }
}
