use std::borrow::Cow;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::loans::holders_by_loan::HoldersByLoan;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_facts::PointFacts;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_regions::ValueRegions;
use crate::ownership::loans::value_write::ValueWrite;
use crate::source::Span;

#[derive(Clone, Copy)]
pub enum KeptBy {
    Value,
    Local { local: BindingId, used: Span },
}

pub struct StoredValues<'b> {
    graph: &'b PointGraph,
    regions: Cow<'b, ValueRegions>,
    writes: FxHashMap<BindingId, Vec<(PointId, &'b ValueWrite)>>,
    replaced_targets: FxHashSet<Span>,
    holders: HoldersByLoan,
}

struct BorrowTrace<'t, 'b> {
    stored: &'t StoredValues<'b>,
    loan: LoanId,
    followed: FxHashSet<(BindingId, PointId)>,
}

impl<'b> StoredValues<'b> {
    pub fn of(graph: &'b PointGraph, regions: &'b ValueRegions) -> Self {
        let mut writes: FxHashMap<BindingId, Vec<(PointId, &ValueWrite)>> = FxHashMap::default();
        for (point, facts) in graph.points() {
            for write in facts.written() {
                writes
                    .entry(write.binding)
                    .or_default()
                    .push((point, write));
            }
        }
        let all = || writes.values().flatten().map(|(_, write)| *write);
        let regions = Self::with_stores(regions, all().filter(|write| write.is_a_store()));
        Self {
            graph,
            replaced_targets: all().filter_map(ValueWrite::replaced_target).collect(),
            holders: HoldersByLoan::of(regions.held()),
            regions,
            writes,
        }
    }

    fn with_stores<'w>(
        regions: &'b ValueRegions,
        stores: impl Iterator<Item = &'w ValueWrite>,
    ) -> Cow<'b, ValueRegions> {
        let mut stores = stores.peekable();
        if stores.peek().is_none() {
            return Cow::Borrowed(regions);
        }
        let mut grown = regions.clone();
        for store in stores {
            grown.flow_into(store.binding, &store.held);
        }
        Cow::Owned(grown.resolved())
    }

    pub fn reach_through(&self, carried: &Holdings, loan: LoanId, at: PointId) -> bool {
        carried.loans().any(|(_, held)| held == loan)
            || (self.sources_holding(carried, loan)).any(|source| self.reach_in(source, loan, at))
    }

    pub fn holder_after(&self, point: PointId, loan: LoanId) -> Option<KeptBy> {
        self.holders.holders(loan).find_map(|local| {
            let used = self.use_after(point, local)?;
            (self.reach_in(local, loan, point)).then_some(KeptBy::Local { local, used })
        })
    }

    fn reach_in(&self, holder: BindingId, loan: LoanId, at: PointId) -> bool {
        let mut trace = BorrowTrace::new(self, loan);
        (self.writes_to(holder)).any(|(from, write)| {
            (*from == at || self.lasts_until(holder, *from, at))
                && trace.reaches(&write.held, *from)
        })
    }

    fn sources_holding<'h>(
        &'h self,
        held: &'h Holdings,
        loan: LoanId,
    ) -> impl Iterator<Item = BindingId> + 'h {
        (held.known().values())
            .filter(move |value| {
                (self.regions.slotted(&Holdings::from(*value))).any(|(_, held)| held == loan)
            })
            .map(|value| value.binding())
    }

    fn writes_to(&self, holder: BindingId) -> impl Iterator<Item = &(PointId, &'b ValueWrite)> {
        self.writes.get(&holder).into_iter().flatten()
    }

    fn is_read_at(&self, read_at: PointId, source: BindingId, from: PointId) -> bool {
        self.first_after(from, source, |facts| {
            (facts.point() == read_at).then_some(())
        })
        .is_some()
    }

    fn lasts_until(&self, holder: BindingId, from: PointId, at: PointId) -> bool {
        self.first_after(from, holder, |facts| {
            (facts.point() == at && !self.replaces(facts, holder)).then_some(())
        })
        .is_some()
    }

    fn use_after(&self, point: PointId, holder: BindingId) -> Option<Span> {
        self.first_after(point, holder, |facts| {
            (facts.used().iter())
                .filter(|used| used.names(holder))
                .map(|used| used.span)
                .find(|span| !self.replaced_targets.contains(span))
        })
    }

    fn first_after<T>(
        &self,
        start: PointId,
        holder: BindingId,
        found: impl Fn(&PointFacts<'_>) -> Option<T>,
    ) -> Option<T> {
        (self.graph).first_after(
            start,
            |facts| found(facts),
            |facts| self.replaces(facts, holder),
        )
    }

    fn replaces(&self, facts: &PointFacts<'_>, holder: BindingId) -> bool {
        self.graph.defines(facts.point(), holder)
            || (facts.written().iter())
                .any(|write| write.binding == holder && write.replaced_target().is_some())
    }
}

impl<'t, 'b> BorrowTrace<'t, 'b> {
    fn new(stored: &'t StoredValues<'b>, loan: LoanId) -> Self {
        Self {
            stored,
            loan,
            followed: FxHashSet::default(),
        }
    }

    fn reaches(&mut self, held: &Holdings, read_at: PointId) -> bool {
        held.loans().any(|(_, held)| held == self.loan)
            || (self.stored.sources_holding(held, self.loan))
                .any(|source| self.is_brought_by(source, read_at))
    }

    fn is_brought_by(&mut self, source: BindingId, read_at: PointId) -> bool {
        self.followed.insert((source, read_at))
            && (self.stored.writes_to(source)).any(|(from, write)| {
                self.stored.is_read_at(read_at, source, *from) && self.reaches(&write.held, *from)
            })
    }
}
