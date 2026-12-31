use super::fact_row::FactRow;
use super::fact_transfer::FactTransfer;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct BackwardFacts {
    entering: Vec<FactRow>,
}

impl BackwardFacts {
    pub fn solved(graph: &PointGraph, facts: usize, transfer: &impl FactTransfer) -> Self {
        let mut solved = Self {
            entering: graph.points().map(|_| FactRow::sized(facts)).collect(),
        };
        while solved.grow((graph, facts), transfer) {}
        solved
    }

    pub fn hold_entering(&self, point: PointId, fact: usize) -> bool {
        self.entering[point.index()].contains(fact)
    }

    fn grow(&mut self, (graph, facts): (&PointGraph, usize), transfer: &impl FactTransfer) -> bool {
        let mut grew = false;
        for (point, point_facts) in graph.points().rev() {
            let mut met = FactRow::sized(facts);
            for successor in point_facts.successors() {
                met.absorb(&self.entering[successor.index()]);
            }
            transfer.transfer(point, &mut met);
            grew |= self.entering[point.index()].absorb(&met);
        }
        grew
    }
}

#[cfg(test)]
mod tests {
    use super::BackwardFacts;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::scope::point_transfer::PointTransfer;

    #[test]
    fn a_fact_holds_on_each_path_that_leads_to_its_start() {
        let mut graph = ControlFlowGraph::default();
        let leading = graph.join(&[PointId::ENTRY]);
        let beside = graph.join(&[PointId::ENTRY]);
        let start = graph.join(&[leading]);
        let after = graph.join(&[start]);
        let mut transfer = PointTransfer::of(1);
        transfer.start(start, 0..1);
        let facts = BackwardFacts::solved(&graph.finished(), 1, &transfer);
        let held = [PointId::ENTRY, leading, beside, start, after]
            .map(|point| facts.hold_entering(point, 0));
        assert_eq!(held, [true, true, false, true, false]);
    }

    #[test]
    fn a_fact_does_not_hold_before_its_end() {
        let mut graph = ControlFlowGraph::default();
        let end = graph.join(&[PointId::ENTRY]);
        let between = graph.join(&[end]);
        let start = graph.join(&[between]);
        let mut transfer = PointTransfer::of(1);
        transfer.end(end, 0..1);
        transfer.start(start, 0..1);
        let facts = BackwardFacts::solved(&graph.finished(), 1, &transfer);
        let held = [PointId::ENTRY, end, between].map(|point| facts.hold_entering(point, 0));
        assert_eq!(held, [false, false, true]);
    }
}
