use rustc_hash::{FxHashMap, FxHashSet};

use super::held_loan::HeldLoan;
use super::overwrite::Overwrite;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::taken_loans::TakenLoans;
use crate::core::BindingId;

#[derive(Default)]
pub struct LiveValues {
    live_before: FxHashMap<BindingId, Vec<LiveUse>>,
}

impl LiveValues {
    pub fn of(
        graph: &PointGraph,
        overwritten: &[Overwrite],
        values: impl IntoIterator<Item = BindingId>,
    ) -> Self {
        let values: FxHashSet<BindingId> = values.into_iter().collect();
        if values.is_empty() {
            return Self::default();
        }
        let ranges = LiveRanges::of(graph, overwritten);
        Self {
            live_before: values
                .into_iter()
                .map(|value| (value, ranges.before_uses_of(value)))
                .collect(),
        }
    }

    pub fn holds_before(&self, point: PointId, value: BindingId, held: HeldLoan) -> bool {
        (self.live_before.get(&value).into_iter().flatten())
            .any(|live| live.taken.include(held) && live.before.contains(&point))
    }
}

struct LiveUse {
    taken: TakenLoans,
    before: FxHashSet<PointId>,
}

struct LiveRanges<'g> {
    graph: &'g PointGraph,
    overwritten: &'g [Overwrite],
    predecessors: Vec<Vec<PointId>>,
    uses: FxHashMap<BindingId, Vec<(TakenLoans, PointId)>>,
}

impl<'g> LiveRanges<'g> {
    fn of(graph: &'g PointGraph, overwritten: &'g [Overwrite]) -> Self {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        let mut uses: FxHashMap<BindingId, Vec<(TakenLoans, PointId)>> = FxHashMap::default();
        for (point, facts) in graph.points() {
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
            let read = (graph.used_values(point))
                .filter(|used| !(overwritten.iter()).any(|written| written.is_written_by(used)));
            for used in read {
                uses.entry(used.binding)
                    .or_default()
                    .push((used.taken, point));
            }
        }
        Self {
            graph,
            overwritten,
            predecessors,
            uses,
        }
    }

    fn before_uses_of(&self, value: BindingId) -> Vec<LiveUse> {
        let mut used: FxHashMap<TakenLoans, FxHashSet<PointId>> = FxHashMap::default();
        for (taken, point) in self.uses.get(&value).into_iter().flatten() {
            used.entry(*taken).or_default().insert(*point);
        }
        (used.into_iter())
            .map(|(taken, uses)| LiveUse {
                taken,
                before: self.before(value, uses),
            })
            .collect()
    }

    fn before(&self, value: BindingId, uses: FxHashSet<PointId>) -> FxHashSet<PointId> {
        let mut live = uses;
        let mut pending: Vec<PointId> = live.iter().copied().collect();
        while let Some(point) = pending.pop() {
            for before in &self.predecessors[point.index()] {
                if !self.replaces(*before, value) && live.insert(*before) {
                    pending.push(*before);
                }
            }
        }
        live
    }

    fn replaces(&self, point: PointId, value: BindingId) -> bool {
        self.graph.defines(point, value)
            || (self.overwritten.iter()).any(|written| written.replaces(value, point))
    }
}

#[cfg(test)]
mod tests {
    use super::{LiveValues, Overwrite};
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_loan::HeldLoan;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::value_use::ValueUse;
    use crate::source::{SourceId, Span};

    #[test]
    fn a_value_is_live_from_its_definition_to_its_last_use_and_around_a_loop() {
        let value = BindingId::from_index(7);
        let held = HeldLoan::from(LoanId::new(0));
        let mut graph = ControlFlowGraph::default();
        let defined = graph.join(&[PointId::ENTRY]);
        graph.define(defined, value);
        let head = graph.join(&[defined]);
        let used = graph.join(&[head]);
        graph.using(
            used,
            ValueUse::of_whole(value, Span::new(SourceId::new(0), 0..1)),
        );
        let back = graph.join(&[used]);
        graph.link(back, head);
        let after = graph.join(&[back]);
        let live = LiveValues::of(&graph.finished(), &[], [value]);
        assert!(!live.holds_before(defined, value, held));
        assert!(live.holds_before(head, value, held));
        assert!(live.holds_before(used, value, held));
        assert!(live.holds_before(back, value, held));
        assert!(!live.holds_before(after, value, held));
        assert!(!live.holds_before(head, BindingId::from_index(8), held));
    }

    #[test]
    fn a_value_defined_and_used_at_one_point_is_live_before_it() {
        let value = BindingId::from_index(7);
        let held = HeldLoan::from(LoanId::new(0));
        let mut graph = ControlFlowGraph::default();
        let start = graph.join(&[PointId::ENTRY]);
        let rebound = graph.join(&[start]);
        graph.define(rebound, value);
        graph.using(
            rebound,
            ValueUse::of_whole(value, Span::new(SourceId::new(0), 0..1)),
        );
        let live = LiveValues::of(&graph.finished(), &[], [value]);
        assert!(live.holds_before(rebound, value, held));
        assert!(live.holds_before(start, value, held));
    }

    #[test]
    fn an_overwrite_ends_the_range_of_the_value_it_replaces() {
        let value = BindingId::from_index(7);
        let held = HeldLoan::from(LoanId::new(0));
        let source = SourceId::new(0);
        let mut graph = ControlFlowGraph::default();
        let defined = graph.join(&[PointId::ENTRY]);
        graph.define(defined, value);
        let between = graph.join(&[defined]);
        let replaced = graph.join(&[between]);
        graph.using(replaced, ValueUse::of_whole(value, Span::new(source, 0..1)));
        let used = graph.join(&[replaced]);
        graph.using(used, ValueUse::of_whole(value, Span::new(source, 2..3)));
        let overwrite = Overwrite {
            target: value,
            written_at: Span::new(source, 0..1),
            point: replaced,
            held: Holdings::default(),
        };
        let live = LiveValues::of(&graph.finished(), &[overwrite], [value]);
        assert!(live.holds_before(used, value, held));
        assert!(!live.holds_before(replaced, value, held));
        assert!(!live.holds_before(between, value, held));
    }
}
