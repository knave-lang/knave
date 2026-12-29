use std::collections::BTreeMap;

use rustc_hash::FxHashMap;

use super::body_record::BodyRecord;
use super::fact_row::FactRow;
use super::forward_facts::{FactTransfer, ForwardFacts};
use super::held_value::HeldValue;
use super::holdings::Holdings;
use super::live_ranges::LiveRanges;
use super::loan_id::LoanId;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::recorded_definitions::RecordedDefinitions;
use super::value_use::UseKind;

#[derive(Default)]
pub struct LoanScope {
    scoped: ScopedLoans,
    entering: ForwardFacts,
}

#[derive(Default)]
struct ScopedLoans {
    facts: FxHashMap<LoanId, usize>,
}

struct ScopeTransfer {
    held: Vec<FactRow>,
    started: FxHashMap<PointId, FactRow>,
}

impl LoanScope {
    pub fn of(ranges: &LiveRanges<'_>, record: &BodyRecord<'_>) -> Self {
        let scoped = ScopedLoans::among(record);
        if scoped.facts.is_empty() {
            return Self::default();
        }
        let transfer = ScopeTransfer {
            held: scoped.held_at_each_point(ranges, record),
            started: scoped.started_by(&record.definitions),
        };
        let entering = ForwardFacts::solved(ranges.graph(), scoped.facts.len(), &transfer);
        Self { scoped, entering }
    }

    pub fn includes(&self, loan: LoanId, point: PointId) -> bool {
        (self.scoped.facts.get(&loan)).is_none_or(|fact| self.entering.hold_entering(point, *fact))
    }
}

impl ScopedLoans {
    fn among(record: &BodyRecord<'_>) -> Self {
        let ended = (record.definitions).ended_by_a_definition(record.regions.held());
        Self {
            facts: (ended.into_iter().enumerate())
                .map(|(fact, loan)| (loan, fact))
                .collect(),
        }
    }

    fn held_at_each_point(&self, ranges: &LiveRanges<'_>, record: &BodyRecord<'_>) -> Vec<FactRow> {
        let mut held: Vec<FactRow> = (ranges.graph().points())
            .map(|_| self.empty_row())
            .collect();
        for (value, read_at) in Self::reads(ranges.graph()) {
            let loans = self.placed_by(value, record);
            for point in ranges.before(read_at.into_iter(), value.binding()) {
                held[point.index()].absorb(&loans);
            }
        }
        for (value, pending) in record.pending.values_in_transit() {
            let loans = self.placed_by(*value, record);
            for point in pending.points() {
                held[point.index()].absorb(&loans);
            }
        }
        held
    }

    fn reads(graph: &PointGraph) -> BTreeMap<HeldValue, Vec<PointId>> {
        let mut reads: BTreeMap<HeldValue, Vec<PointId>> = BTreeMap::new();
        for (point, _) in graph.points() {
            for read in (graph.uses(point).iter()).filter(|used| used.kind == UseKind::Read) {
                reads.entry(read.value).or_default().push(point);
            }
        }
        reads
    }

    fn placed_by(&self, value: HeldValue, record: &BodyRecord<'_>) -> FactRow {
        let mut placed = self.empty_row();
        for loan in record.regions.of_holdings(&Holdings::from(value)) {
            if let Some(fact) = self.facts.get(&loan) {
                placed.set(*fact);
            }
        }
        placed
    }

    fn started_by(&self, definitions: &RecordedDefinitions) -> FxHashMap<PointId, FactRow> {
        let mut started = FxHashMap::default();
        for (point, loan) in definitions.lent() {
            if let Some(fact) = self.facts.get(loan) {
                (started.entry(*point))
                    .or_insert_with(|| self.empty_row())
                    .set(*fact);
            }
        }
        started
    }

    fn empty_row(&self) -> FactRow {
        FactRow::sized(self.facts.len())
    }
}

impl FactTransfer for ScopeTransfer {
    fn transfer(&self, point: PointId, facts: &mut FactRow) {
        facts.meet(&self.held[point.index()]);
        if let Some(started) = self.started.get(&point) {
            facts.absorb(started);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LoanScope;
    use crate::core::BindingId;
    use crate::ownership::loans::body_record::BodyRecord;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::defined_local::{DefinedLocal, DefinitionKind};
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::live_ranges::LiveRanges;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::pending_operands::PendingOperands;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::point_range::PointRange;
    use crate::ownership::loans::recorded_definitions::RecordedDefinitions;
    use crate::ownership::loans::value_regions::ValueRegions;
    use crate::ownership::loans::value_use::ValueUse;
    use crate::source::{SourceId, Span};
    use crate::types::Type;

    const VALUE: BindingId = BindingId::from_index(1);
    const LOAN: LoanId = LoanId::Lent(0);

    #[derive(Default)]
    struct ScopeFixture {
        graph: ControlFlowGraph,
        regions: ValueRegions,
        definitions: RecordedDefinitions,
        pending: PendingOperands,
    }

    impl ScopeFixture {
        fn after(&mut self, point: PointId) -> PointId {
            self.graph.join(&[point])
        }

        fn defined_after(&mut self, point: PointId, held: &Holdings) -> PointId {
            let defined = self.after(point);
            self.graph.define(defined, VALUE);
            self.regions.flow_into(VALUE, held);
            let local = DefinedLocal {
                binding: VALUE,
                ty: &Type::unit(),
                kind: DefinitionKind::Bound,
            };
            self.definitions.record(defined, local, held);
            self.pending.carry(held, PointRange::at(defined));
            defined
        }

        fn read_after(&mut self, point: PointId) -> PointId {
            let read = self.after(point);
            let span = Span::new(SourceId::new(0), 0..1);
            (self.graph).using(read, ValueUse::read(HeldValue::of(VALUE), span));
            read
        }

        fn joined(&mut self, points: &[PointId]) -> PointId {
            self.graph.join(points)
        }

        fn scope(self) -> LoanScope {
            let graph = self.graph.finished();
            let record = BodyRecord {
                regions: self.regions.resolved(),
                definitions: self.definitions,
                pending: self.pending,
                ..BodyRecord::default()
            };
            LoanScope::of(&LiveRanges::of(&graph), &record)
        }
    }

    #[test]
    fn a_loan_starts_at_a_definition_later_than_its_creation() {
        let mut fixture = ScopeFixture::default();
        let created = fixture.joined(&[PointId::ENTRY]);
        let defined = fixture.defined_after(created, &Holdings::from(LOAN));
        let read = fixture.read_after(defined);
        let reset = fixture.defined_after(read, &Holdings::default());
        let after_reset = fixture.joined(&[reset]);
        let scope = fixture.scope();
        assert!(!scope.includes(LOAN, created));
        assert!(scope.includes(LOAN, read));
        assert!(!scope.includes(LOAN, after_reset));
    }

    #[test]
    fn a_reset_on_one_arm_ends_the_loan_only_on_that_arm() {
        let mut fixture = ScopeFixture::default();
        let bound = fixture.defined_after(PointId::ENTRY, &Holdings::from(LOAN));
        let read = fixture.read_after(bound);
        let reset = fixture.defined_after(read, &Holdings::default());
        let kept = fixture.read_after(read);
        let after_reset = fixture.joined(&[reset]);
        let joined = fixture.joined(&[after_reset, kept]);
        let later = fixture.read_after(joined);
        let scope = fixture.scope();
        assert!(!scope.includes(LOAN, after_reset));
        assert!(scope.includes(LOAN, joined));
        assert!(scope.includes(LOAN, later));
    }

    #[test]
    fn a_reset_on_both_arms_ends_the_loan_after_the_join() {
        let mut fixture = ScopeFixture::default();
        let bound = fixture.defined_after(PointId::ENTRY, &Holdings::from(LOAN));
        let read = fixture.read_after(bound);
        let first = fixture.defined_after(read, &Holdings::default());
        let second = fixture.defined_after(read, &Holdings::default());
        let joined = fixture.joined(&[first, second]);
        let later = fixture.read_after(joined);
        let scope = fixture.scope();
        assert!(!scope.includes(LOAN, joined));
        assert!(!scope.includes(LOAN, later));
    }

    #[test]
    fn a_reset_at_a_back_edge_ends_the_loan_for_the_next_pass() {
        let mut fixture = ScopeFixture::default();
        let head = fixture.joined(&[PointId::ENTRY]);
        let body = fixture.defined_after(head, &Holdings::from(LOAN));
        let read = fixture.read_after(body);
        let reset = fixture.defined_after(read, &Holdings::default());
        fixture.graph.link(reset, head);
        let exit = fixture.read_after(read);
        let scope = fixture.scope();
        assert!(scope.includes(LOAN, reset));
        assert!(!scope.includes(LOAN, head));
        assert!(scope.includes(LOAN, exit));
    }

    #[test]
    fn a_reset_while_an_operand_holds_the_value_keeps_the_loan_until_the_call() {
        let mut fixture = ScopeFixture::default();
        let bound = fixture.defined_after(PointId::ENTRY, &Holdings::from(LOAN));
        let operand = fixture.read_after(bound);
        let reset = fixture.defined_after(operand, &Holdings::default());
        let changed = fixture.joined(&[reset]);
        let call = fixture.joined(&[changed]);
        let after_call = fixture.joined(&[call]);
        let past_the_call = fixture.joined(&[after_call]);
        let pending = PointRange::new(operand, call);
        (fixture.pending).hold(&Holdings::from(HeldValue::of(VALUE)), pending);
        let scope = fixture.scope();
        assert!(scope.includes(LOAN, changed));
        assert!(!scope.includes(LOAN, past_the_call));
    }
}
