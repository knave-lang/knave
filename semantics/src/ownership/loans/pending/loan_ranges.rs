use rustc_hash::FxHashMap;

use super::point_range::PointRange;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct LoanRanges {
    ranges: FxHashMap<LoanId, Vec<PointRange>>,
}

impl LoanRanges {
    pub fn add(&mut self, loan: LoanId, range: PointRange) {
        self.ranges.entry(loan).or_default().push(range);
    }

    pub fn include(&self, loan: LoanId) -> bool {
        self.ranges.contains_key(&loan)
    }

    pub fn hold_at(&self, loan: LoanId, point: PointId, graph: &PointGraph) -> bool {
        let mut ranges = self.ranges.get(&loan).into_iter().flatten();
        ranges.any(|range| {
            range.contains(point)
                && (range.is_on_every_path() || graph.reachable_from(point).contains(&range.last()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::LoanRanges;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::pending::PointRange;
    use crate::ownership::loans::point_graph::PointGraph;
    use crate::ownership::loans::point_id::PointId;

    const LOAN: LoanId = LoanId::Lent(0);
    const OTHER: LoanId = LoanId::Lent(1);

    struct GraphFixture;

    impl GraphFixture {
        fn straight(points: usize) -> PointGraph {
            let mut graph = ControlFlowGraph::default();
            (1..points).fold(PointId::ENTRY, |last, _| graph.join(&[last]));
            graph.finished()
        }
    }

    #[test]
    fn a_loan_is_held_where_no_path_leads_to_the_end_of_its_range_only_on_every_path() {
        let mut graph = ControlFlowGraph::default();
        let decided = graph.join(&[PointId::ENTRY]);
        let stopped = graph.join(&[decided]);
        let other = graph.join(&[decided]);
        let call = graph.join(&[other]);
        let mut ranges = LoanRanges::default();
        ranges.add(LOAN, PointRange::new(decided, call));
        ranges.add(OTHER, PointRange::new(decided, call).on_every_path());
        let graph = graph.finished();
        assert!(ranges.hold_at(LOAN, other, &graph));
        assert!(!ranges.hold_at(LOAN, stopped, &graph));
        assert!(ranges.hold_at(OTHER, stopped, &graph));
    }

    #[test]
    fn a_loan_is_held_only_at_the_points_of_its_own_ranges() {
        let mut ranges = LoanRanges::default();
        ranges.add(LOAN, PointRange::new(PointId::new(1), PointId::new(1)));
        ranges.add(LOAN, PointRange::new(PointId::new(3), PointId::new(3)));
        ranges.add(OTHER, PointRange::new(PointId::new(2), PointId::new(2)));
        let graph = GraphFixture::straight(5);
        let held: Vec<bool> = (0..5)
            .map(|index| ranges.hold_at(LOAN, PointId::new(index), &graph))
            .collect();
        assert_eq!(held, [false, true, false, true, false]);
    }

    #[test]
    fn only_a_loan_with_a_range_is_included() {
        let mut ranges = LoanRanges::default();
        ranges.add(LOAN, PointRange::new(PointId::ENTRY, PointId::ENTRY));
        assert!(ranges.include(LOAN) && !ranges.include(OTHER));
    }
}
