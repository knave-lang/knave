use rustc_hash::FxHashMap;

use super::body_facts::BodyFacts;
use super::body_record::BodyRecord;
use super::closure::Closure;
use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::lending::Lending;
use super::lent_place::LentPlace;
use super::loan_partners::LoanPartners;
use super::losses::Losses;
use super::lost_lenders::LostLenders;
use super::lost_loans::LostLoans;
use super::lost_slots::LostSlots;
use super::lost_values::LostValues;
use super::scope::RestoredLoans;
use crate::core::BindingId;

pub struct FinishedBody<'w> {
    graph: ControlFlowGraph,
    record: BodyRecord<'w>,
    losses: Losses<'w>,
}

impl<'w> FinishedBody<'w> {
    pub fn new(graph: ControlFlowGraph, record: BodyRecord<'w>, losses: Losses<'w>) -> Self {
        Self {
            graph,
            record,
            losses,
        }
    }

    pub fn returning(mut self, returned: Holdings, closures: Vec<Closure<'w>>) -> Self {
        self.record.returned = returned;
        self.record.closures = closures;
        self
    }

    pub fn facts(self) -> BodyFacts<'w> {
        BodyFacts::new(self.graph.finished(), self.record)
    }

    pub fn lost_lenders(&self) -> Option<LostLenders> {
        self.may_lose_a_loan()
            .then(|| LostLenders::among(&self.record, &self.losses))
            .filter(|lenders| !lenders.is_empty())
    }

    fn may_lose_a_loan(&self) -> bool {
        !(self.record.returned.lost().is_empty()
            && self.losses.defined.is_empty()
            && self.losses.stored_into.is_empty()
            && self.losses.received.is_empty())
    }

    pub fn lost_loans<'b>(
        &'b self,
        lenders: &'b LostLenders,
        restored: &FinishedBody<'_>,
    ) -> LostLoans<'b> {
        let partners = LoanPartners::between(&self.record.loans, &restored.record.loans);
        LostLoans::new((&self.record, &self.losses.received), lenders, partners)
    }

    pub fn restoring(mut self, lost: &LostLoans<'_>) -> Self {
        let values = LostValues::within(
            self.record.regions_without_replacements(),
            self.lost_slots(),
        );
        let held = values.bindings().flat_map(|binding| {
            (lost.held_by(binding).into_iter()).map(move |loan| (binding, loan))
        });
        self.record.restored = RestoredLoans::new(held, lost.lenders().bindings().clone());
        if values.reach(&self.record.returned) {
            self.record.returned = self.record.returned.merged(lost.returned());
        }
        for received in &self.losses.received {
            for loan in lost.received_by(received.callee) {
                (self.record.loans.loan_mut(loan).life_mut()).pass_over(received.wait);
            }
        }
        self
    }

    fn lost_slots(&self) -> FxHashMap<BindingId, LostSlots> {
        let mut lost = self.losses.defined.clone();
        for root in self.roots_stored_into() {
            lost.insert(root, LostSlots::everywhere());
        }
        lost
    }

    fn roots_stored_into(&self) -> impl Iterator<Item = BindingId> + '_ {
        (self.losses.stored_into.iter())
            .flat_map(|target| self.record.regions.of_holdings(target))
            .map(|loan| self.record.loans.loan(loan).lending())
            .map(Lending::lent)
            .filter(LentPlace::is_exclusive)
            .map(|lent| lent.root())
    }
}

#[cfg(test)]
mod tests {
    use super::FinishedBody;
    use crate::core::ReferenceKind;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::body_record::BodyRecord;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::lending::Lending;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_kind::LoanKind;
    use crate::ownership::loans::loan_place::LoanPlace;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::losses::{Losses, Received};
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::waiting::CallWait;

    struct WalkFixture {
        source: LambdaSource,
    }

    impl WalkFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn main ()\n  (local v 1)\n  (local w 2)\n  (local a v)\n  (local b w)\n  (println a b))",
                ),
            }
        }

        fn walk(&self, lent: &[&str], points_before_the_call: usize) -> FinishedBody<'_> {
            let mut graph = ControlFlowGraph::default();
            let call =
                (0..points_before_the_call).fold(PointId::ENTRY, |point, _| graph.join(&[point]));
            let mut loans = LoanTable::default();
            for reader in lent {
                loans.record(self.lending(reader), PointId::ENTRY);
            }
            let held = (loans.ids())
                .map(Holdings::from)
                .fold(Holdings::default(), Holdings::merged);
            let losses = Losses {
                unfollowed: vec![held.clone()],
                received: vec![Received {
                    callee: self.source.bound("a"),
                    wait: CallWait {
                        evaluated_at: PointId::ENTRY,
                        called_at: call,
                    },
                    held,
                }],
                ..Losses::default()
            };
            let record = BodyRecord {
                loans,
                ..BodyRecord::default()
            };
            FinishedBody::new(graph, record, losses)
        }

        fn received(divided: FinishedBody<'_>, whole: &FinishedBody<'_>) -> Vec<(PointId, LoanId)> {
            let lenders = divided.lost_lenders().expect("the walk loses a loan");
            let lost = whole.lost_loans(&lenders, &divided);
            let restored = divided.restoring(&lost);
            let graph = restored.graph.finished();
            let loans = restored.record.loans;
            (graph.points())
                .flat_map(|(point, _)| loans.ids().map(move |loan| (point, loan)))
                .filter(|(point, loan)| loans.loan(*loan).life().is_passed_at(*point))
                .collect()
        }

        fn lending(&self, reader: &str) -> Lending {
            let read = self.source.bound(reader);
            let place = LoanPlace::of(read).expect("a local is a place");
            Lending::new(place, <dyn LoanKind>::of(ReferenceKind::Shared), read.span)
        }
    }

    #[test]
    fn a_call_receives_the_loans_of_the_other_walk_from_its_first_argument_on() {
        let fixture = WalkFixture::new();
        let divided = fixture.walk(&["a", "b"], 2);
        let whole = fixture.walk(&["b"], 3);
        assert_eq!(
            WalkFixture::received(divided, &whole),
            [
                (PointId::new(1), LoanId::Lent(1)),
                (PointId::new(2), LoanId::Lent(1))
            ]
        );
    }
}
