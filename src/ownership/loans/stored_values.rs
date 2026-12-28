use std::borrow::Cow;

use rustc_hash::{FxHashMap, FxHashSet};

use super::holders_by_loan::HoldersByLoan;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::point_facts::PointFacts;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::value_regions::ValueRegions;
use super::value_write::ValueWrite;
use crate::core::BindingId;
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
        self.regions.hold(carried, loan)
            && (carried.loans().any(|(_, held)| held == loan)
                || (carried.values()).any(|value| {
                    self.regions.hold(&Holdings::from(value), loan)
                        && self.reach_in(value.binding(), loan, at)
                }))
    }

    pub fn holder_after(&self, point: PointId, loan: LoanId) -> Option<KeptBy> {
        self.holders.holders(loan).find_map(|local| {
            let used = self.use_after(point, local)?;
            (self.reach_in(local, loan, point)).then_some(KeptBy::Local { local, used })
        })
    }

    fn reach_in(&self, holder: BindingId, loan: LoanId, at: PointId) -> bool {
        let writes = self.writes.get(&holder).map_or(&[][..], Vec::as_slice);
        writes
            .iter()
            .filter(|(_, write)| self.regions.hold(&write.held, loan))
            .any(|(from, _)| *from == at || self.lasts_until(holder, *from, at))
    }

    fn lasts_until(&self, holder: BindingId, from: PointId, at: PointId) -> bool {
        self.first_after(from, holder, |facts| {
            (facts.point() == at && !self.replaces(facts, holder)).then_some(())
        })
        .is_some()
    }

    fn use_after(&self, point: PointId, holder: BindingId) -> Option<Span> {
        self.first_after(point, holder, |facts| {
            (facts.uses_of(holder)).find(|span| !self.replaced_targets.contains(span))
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
