use std::collections::BTreeMap;

use rustc_hash::{FxHashMap, FxHashSet};

use super::fact_row::FactRow;
use super::fact_transfer::FactTransfer;
use super::forward_facts::ForwardFacts;
use super::live_ranges::LiveRanges;
use crate::core::BindingId;
use crate::ownership::loans::body_record::BodyRecord;
use crate::ownership::loans::held_value::HeldValue;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::loan_table::LoanTable;
use crate::ownership::loans::locals::{RecordedDefinitions, UseKind};
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct LoanScope {
    scoped: ScopedLoans,
    entering: ForwardFacts,
    repeated: FxHashSet<LoanId>,
}

#[derive(Default)]
struct ScopedLoans {
    facts: FxHashMap<LoanId, usize>,
}

struct ScopeTransfer {
    held: Vec<FactRow>,
    started: FxHashMap<PointId, FactRow>,
}

struct RepeatTransfer<'s> {
    scope: &'s ScopeTransfer,
    freed: FxHashMap<PointId, FactRow>,
}

impl LoanScope {
    pub fn of(ranges: &LiveRanges<'_>, record: &BodyRecord<'_>, ended: &FxHashSet<LoanId>) -> Self {
        let scoped = ScopedLoans::among(ended);
        if scoped.facts.is_empty() {
            return Self::default();
        }
        let transfer = ScopeTransfer {
            held: scoped.held_at_each_point(ranges, record),
            started: scoped.started_by(&record.definitions),
        };
        let entering = ForwardFacts::solved(ranges.graph(), scoped.facts.len(), &transfer);
        let scope = Self {
            scoped,
            entering,
            ..Self::default()
        };
        let repeated = scope.lasting_until_made_again(ranges.graph(), (record, &transfer));
        Self { repeated, ..scope }
    }

    pub fn includes(&self, loan: LoanId, point: PointId) -> bool {
        (self.scoped.facts.get(&loan)).is_none_or(|fact| self.entering.hold_entering(point, *fact))
    }

    pub fn lasts_until_made_again(&self, loan: LoanId) -> bool {
        self.repeated.contains(&loan)
    }

    fn lasting_until_made_again(
        &self,
        graph: &PointGraph,
        (record, scope): (&BodyRecord<'_>, &ScopeTransfer),
    ) -> FxHashSet<LoanId> {
        let met = (self.scoped).entering_where_made(&self.entering, &record.loans);
        if met.is_empty() {
            return met;
        }
        let transfer = RepeatTransfer {
            scope,
            freed: self.scoped.freed_by_a_new_lender(graph, &record.loans),
        };
        let unfreed = ForwardFacts::solved(graph, self.scoped.facts.len(), &transfer);
        (self.scoped).entering_where_made(&unfreed, &record.loans)
    }
}

impl ScopedLoans {
    fn among(ended: &FxHashSet<LoanId>) -> Self {
        Self {
            facts: (ended.iter().enumerate())
                .map(|(fact, loan)| (*loan, fact))
                .collect(),
        }
    }

    fn held_at_each_point(&self, ranges: &LiveRanges<'_>, record: &BodyRecord<'_>) -> Vec<FactRow> {
        let mut held: Vec<FactRow> = (ranges.graph().points())
            .map(|_| self.empty_row())
            .collect();
        for (value, read_at) in Self::uses(ranges.graph(), UseKind::Read) {
            let live = ranges.live_before_taking(read_at.into_iter(), value.binding());
            Self::hold(&mut held, live, &self.placed_by(value, record));
        }
        for (value, dropped_at) in Self::uses(ranges.graph(), UseKind::Dropped) {
            let live = ranges.live_before_dropping(dropped_at.into_iter(), value.binding());
            Self::hold(&mut held, live, &self.placed_by(value, record));
        }
        for (value, pending) in record.pending.values_in_transit() {
            let live = ranges.leading_to_the_end_of(*pending);
            Self::hold(&mut held, live, &self.placed_by(*value, record));
        }
        held
    }

    fn hold(held: &mut [FactRow], live: FxHashSet<PointId>, loans: &FactRow) {
        for point in live {
            held[point.index()].absorb(loans);
        }
    }

    fn uses(graph: &PointGraph, kind: UseKind) -> BTreeMap<HeldValue, Vec<PointId>> {
        let mut uses: BTreeMap<HeldValue, Vec<PointId>> = BTreeMap::new();
        for (point, facts) in graph.points() {
            for used in (facts.uses().iter()).filter(|used| used.kind == kind) {
                uses.entry(used.value).or_default().push(point);
            }
        }
        uses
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

    fn entering_where_made(&self, entering: &ForwardFacts, loans: &LoanTable) -> FxHashSet<LoanId> {
        (self.facts.iter())
            .filter(|(loan, fact)| {
                let made = loans.loan(**loan);
                made.lending().lent().is_exclusive()
                    && entering.hold_entering(made.made_at(), **fact)
            })
            .map(|(loan, _)| *loan)
            .collect()
    }

    fn freed_by_a_new_lender(
        &self,
        graph: &PointGraph,
        loans: &LoanTable,
    ) -> FxHashMap<PointId, FactRow> {
        let mut lent: FxHashMap<BindingId, FactRow> = FxHashMap::default();
        for (loan, fact) in &self.facts {
            (lent.entry(loans.lender_of(*loan)))
                .or_insert_with(|| self.empty_row())
                .set(*fact);
        }
        let mut freed: FxHashMap<PointId, FactRow> = FxHashMap::default();
        for (point, _) in graph.points() {
            for loans in (graph.defined_values(point)).filter_map(|defined| lent.get(&defined)) {
                (freed.entry(point))
                    .or_insert_with(|| self.empty_row())
                    .absorb(loans);
            }
        }
        freed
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

impl FactTransfer for RepeatTransfer<'_> {
    fn transfer(&self, point: PointId, facts: &mut FactRow) {
        self.scope.transfer(point, facts);
        if let Some(freed) = self.freed.get(&point) {
            facts.remove(freed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LoanScope;
    use crate::core::{BindingId, ReferenceKind};
    use crate::ownership::loans::body_record::BodyRecord;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::lending::Lending;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_kind::LoanKind;
    use crate::ownership::loans::loan_place::LoanPlace;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::locals::{DefinedLocal, DefinitionKind, RecordedDefinitions};
    use crate::ownership::loans::pending::{PendingOperands, PendingPoints, PointRange};
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::scope::LiveRanges;
    use crate::ownership::loans::value_regions::ValueRegions;
    use crate::ownership::loans::value_use::ValueUse;
    use crate::source::{SourceId, Span};
    use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

    const VALUE: BindingId = BindingId::from_index(1);
    const LENDER: BindingId = BindingId::from_index(2);
    const LOAN: LoanId = LoanId::Lent(0);

    #[derive(Default)]
    struct ScopeFixture {
        graph: ControlFlowGraph,
        loans: LoanTable,
        regions: ValueRegions,
        definitions: RecordedDefinitions,
        pending: PendingOperands,
    }

    impl ScopeFixture {
        fn lent_after(&mut self, point: PointId, kind: ReferenceKind) -> PointId {
            let made = self.after(point);
            let lending = Lending::new(Self::lender(), <dyn LoanKind>::of(kind), Self::span());
            assert_eq!(self.loans.record(lending, made), LOAN);
            made
        }

        fn lender() -> LoanPlace {
            let local = TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Local(LENDER)),
                ty: Type::unit(),
                span: Self::span(),
            };
            LoanPlace::of(&local).expect("a local is a place")
        }

        fn replaced_lender_after(&mut self, point: PointId) -> PointId {
            let replaced = self.after(point);
            self.graph.define(replaced, LENDER);
            replaced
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
            self.pending.carry(held, PointRange::new(defined, defined));
            defined
        }

        fn read_after(&mut self, point: PointId) -> PointId {
            let read = self.after(point);
            let used = ValueUse::read(HeldValue::of(VALUE), Self::span());
            self.graph.using(read, used);
            read
        }

        fn after(&mut self, point: PointId) -> PointId {
            self.graph.join(&[point])
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }

        fn joined(&mut self, points: &[PointId]) -> PointId {
            self.graph.join(points)
        }

        fn scope(self) -> LoanScope {
            let graph = self.graph.finished();
            let record = BodyRecord {
                loans: self.loans,
                regions: self.regions.resolved(),
                definitions: self.definitions,
                pending: self.pending,
                ..BodyRecord::default()
            };
            let ended = (record.definitions).ended_by_a_definition(record.regions.held());
            LoanScope::of(&LiveRanges::of(&graph, &[]), &record, &ended)
        }
    }

    #[test]
    fn a_loan_starts_at_a_definition_later_than_its_creation() {
        let mut fixture = ScopeFixture::default();
        let created = fixture.lent_after(PointId::ENTRY, ReferenceKind::Shared);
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
        let lent = fixture.lent_after(PointId::ENTRY, ReferenceKind::Shared);
        let bound = fixture.defined_after(lent, &Holdings::from(LOAN));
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
        let lent = fixture.lent_after(PointId::ENTRY, ReferenceKind::Shared);
        let bound = fixture.defined_after(lent, &Holdings::from(LOAN));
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
        let lent = fixture.lent_after(head, ReferenceKind::Shared);
        let body = fixture.defined_after(lent, &Holdings::from(LOAN));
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
        let lent = fixture.lent_after(PointId::ENTRY, ReferenceKind::Shared);
        let bound = fixture.defined_after(lent, &Holdings::from(LOAN));
        let operand = fixture.read_after(bound);
        let reset = fixture.defined_after(operand, &Holdings::default());
        let changed = fixture.joined(&[reset]);
        let call = fixture.joined(&[changed]);
        let after_call = fixture.joined(&[call]);
        let past_the_call = fixture.joined(&[after_call]);
        let pending = PendingPoints::until_the_call(operand, call);
        (fixture.pending).hold(&Holdings::from(HeldValue::of(VALUE)), pending);
        let scope = fixture.scope();
        assert!(scope.includes(LOAN, changed));
        assert!(!scope.includes(LOAN, past_the_call));
    }

    impl ScopeFixture {
        fn read_in_the_next_pass(kind: ReferenceKind) -> LoanScope {
            Self::looped(kind, |fixture, defined| fixture.after(defined))
        }

        fn looped(
            kind: ReferenceKind,
            rest_of_the_pass: impl Fn(&mut Self, PointId) -> PointId,
        ) -> LoanScope {
            let mut fixture = Self::default();
            let bound = fixture.defined_after(PointId::ENTRY, &Holdings::default());
            let head = fixture.joined(&[bound]);
            let made = fixture.lent_after(head, kind);
            let read = fixture.read_after(made);
            let defined = fixture.defined_after(read, &Holdings::from(LOAN));
            let end = rest_of_the_pass(&mut fixture, defined);
            fixture.graph.link(end, head);
            fixture.scope()
        }
    }

    #[test]
    fn a_mut_loan_read_in_the_next_pass_lasts_until_it_is_made_again() {
        let scope = ScopeFixture::read_in_the_next_pass(ReferenceKind::Mutable);
        assert!(scope.lasts_until_made_again(LOAN));
    }

    #[test]
    fn a_shared_loan_never_meets_itself() {
        let scope = ScopeFixture::read_in_the_next_pass(ReferenceKind::Shared);
        assert!(!scope.lasts_until_made_again(LOAN));
    }

    #[test]
    fn a_mut_loan_that_a_reset_ends_is_over_before_it_is_made_again() {
        let scope = ScopeFixture::looped(ReferenceKind::Mutable, |fixture, defined| {
            fixture.defined_after(defined, &Holdings::default())
        });
        assert!(!scope.lasts_until_made_again(LOAN));
    }

    #[test]
    fn a_mut_loan_of_a_lender_replaced_since_is_not_made_again() {
        let scope = ScopeFixture::looped(ReferenceKind::Mutable, |fixture, defined| {
            fixture.replaced_lender_after(defined)
        });
        assert!(!scope.lasts_until_made_again(LOAN));
    }

    #[test]
    fn a_mut_loan_on_an_arm_that_leaves_its_lender_lasts_until_it_is_made_again() {
        let scope = ScopeFixture::looped(ReferenceKind::Mutable, |fixture, defined| {
            let replaced = fixture.replaced_lender_after(defined);
            let kept = fixture.after(defined);
            fixture.joined(&[replaced, kept])
        });
        assert!(scope.lasts_until_made_again(LOAN));
    }
}
