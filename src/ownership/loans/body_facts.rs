use std::cell::LazyCell;
use std::collections::BTreeSet;

use super::access_facts::AccessFacts;
use super::body_exits::BodyExits;
use super::closure::Closure;
use super::control_flow_graph::ControlFlowGraph;
use super::holders_by_loan::HoldersByLoan;
use super::live_loan::LiveLoan;
use super::live_values::LiveValues;
use super::loan_conflict::LoanConflict;
use super::loan_holder::LoanHolder;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::loans_by_root::LoansByRoot;
use super::opaque_results::OpaqueResults;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::point_graph::PointGraph;
use super::received_loan::ReceivedLoan;
use super::result_loans::ResultLoans;
use super::value_origins::ValueOrigins;
use super::value_regions::{UnenclosedRegions, ValueRegions};
use crate::core::BindingId;

struct AccessMoment<'a> {
    facts: &'a PointFacts<'a>,
    access: &'a PlaceAccess,
}

impl AccessMoment<'_> {
    fn spares_enclosed_loans(&self) -> bool {
        self.access.kind().spares_enclosed_loans()
    }

    fn receives(&self, loan: LoanId) -> bool {
        let received = self.facts.received();
        received.contains(&ReceivedLoan::Used(loan))
            || (!self.spares_enclosed_loans() && received.contains(&ReceivedLoan::Enclosed(loan)))
    }
}

struct LiveLoanFinder<'b> {
    loans: &'b LoanTable,
    values: LiveValues,
    result: ResultLoans,
    lent: LoansByRoot,
    holders: HoldersByLoan,
    called: &'b OpaqueResults,
    unenclosed: &'b UnenclosedRegions,
    held_by_opaque_results: BTreeSet<LoanId>,
}

pub struct BodyFacts<'w> {
    graph: LazyCell<PointGraph, Box<dyn FnOnce() -> PointGraph>>,
    loans: LoanTable,
    regions: ValueRegions,
    unenclosed_regions: UnenclosedRegions,
    exits: BodyExits<'w>,
    closures: Vec<Closure<'w>>,
    opaque_results: OpaqueResults,
}

impl<'w> BodyFacts<'w> {
    pub fn new(graph: ControlFlowGraph, loans: LoanTable, regions: ValueRegions) -> Self {
        Self {
            graph: LazyCell::new(Box::new(move || graph.finished())),
            loans,
            unenclosed_regions: UnenclosedRegions::of(&regions),
            regions: regions.resolved(),
            exits: BodyExits::default(),
            closures: Vec::new(),
            opaque_results: OpaqueResults::default(),
        }
    }

    pub fn leaving_by(self, exits: BodyExits<'w>) -> Self {
        Self { exits, ..self }
    }

    pub fn with_closures(self, closures: Vec<Closure<'w>>, opaque_results: OpaqueResults) -> Self {
        Self {
            closures,
            opaque_results,
            ..self
        }
    }

    pub fn closures(&self) -> &[Closure<'w>] {
        &self.closures
    }

    pub fn accesses_with_every_live_loan(&self) -> Vec<AccessFacts<'_>> {
        let finder = self.live_loan_finder();
        self.each_access(|facts, access| self.every_live_loan(facts, access, &finder))
    }

    pub fn origins(&self) -> ValueOrigins<'_> {
        ValueOrigins::new(&self.loans, &self.regions, &self.exits)
            .beside_calls_of(&self.opaque_results)
    }

    pub fn conflicts(&self) -> Vec<LoanConflict<'_>> {
        if self.loans.is_empty() {
            return Vec::new();
        }
        self.accesses()
            .iter()
            .flat_map(|access| access.conflicts(&self.graph))
            .collect()
    }

    fn accesses(&self) -> Vec<AccessFacts<'_>> {
        let finder = self.live_loan_finder();
        self.each_access(|facts, access| self.live_loans(facts, access, &finder))
    }

    fn live_loan_finder(&self) -> LiveLoanFinder<'_> {
        let returned = self.regions.of_holdings(&self.exits.returned);
        let holders = HoldersByLoan::of(&self.regions);
        LiveLoanFinder {
            loans: &self.loans,
            values: LiveValues::of(&self.graph, holders.holding_values()),
            result: ResultLoans::of(&self.graph, &self.loans, &returned),
            lent: LoansByRoot::of(&self.loans),
            holders,
            called: &self.opaque_results,
            unenclosed: &self.unenclosed_regions,
            held_by_opaque_results: self.regions.of_holdings(self.opaque_results.held()),
        }
    }

    fn each_access<'s>(
        &'s self,
        live_loans: impl Fn(&PointFacts<'s>, &'s PlaceAccess) -> Vec<LiveLoan<'s>>,
    ) -> Vec<AccessFacts<'s>> {
        self.graph
            .points()
            .flat_map(|(point, facts)| {
                facts
                    .accesses()
                    .iter()
                    .map(|access| AccessFacts::new(point, access, live_loans(&facts, access)))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn live_loans<'s>(
        &self,
        facts: &PointFacts<'_>,
        access: &PlaceAccess,
        finder: &LiveLoanFinder<'s>,
    ) -> Vec<LiveLoan<'s>> {
        let lent_from_the_place = finder
            .lent
            .lent_from(access.place().root())
            .iter()
            .copied()
            .filter(|loan| {
                self.loans
                    .loan(*loan)
                    .lending()
                    .lent()
                    .overlaps(access.place())
            });
        finder.listed(lent_from_the_place, &AccessMoment { facts, access })
    }

    fn every_live_loan<'s>(
        &'s self,
        facts: &PointFacts<'_>,
        access: &PlaceAccess,
        finder: &LiveLoanFinder<'s>,
    ) -> Vec<LiveLoan<'s>> {
        finder.listed(self.loans.ids(), &AccessMoment { facts, access })
    }
}

impl<'b> LiveLoanFinder<'b> {
    fn listed(
        &self,
        candidates: impl Iterator<Item = LoanId>,
        moment: &AccessMoment<'_>,
    ) -> Vec<LiveLoan<'b>> {
        let mut live: Vec<_> = candidates
            .filter(|loan| !moment.access.is_lent_as(*loan))
            .filter_map(|loan| {
                Some(LiveLoan::new(
                    self.loans.loan(loan),
                    self.holder(loan, moment)?,
                ))
            })
            .collect();
        live.sort_by_key(LiveLoan::source_order);
        live
    }

    fn holder(&self, loan: LoanId, moment: &AccessMoment<'_>) -> Option<LoanHolder> {
        if moment.spares_enclosed_loans() && self.called.are_lent_by_a_call(loan) {
            return None;
        }
        let point = moment.facts.point();
        self.holders
            .holders(loan)
            .find(|value| self.holds_at(moment, *value, loan))
            .map(LoanHolder::Value)
            .or_else(|| moment.receives(loan).then_some(LoanHolder::Call))
            .or_else(|| {
                self.result
                    .holds_at(loan, point)
                    .then_some(LoanHolder::Result)
            })
    }

    fn holds_at(&self, moment: &AccessMoment<'_>, value: BindingId, loan: LoanId) -> bool {
        let point = moment.facts.point();
        if moment.spares_enclosed_loans() {
            return self.values.is_directly_used_after(point, value)
                && self.unenclosed.may_hold(value, loan);
        }
        self.values.is_used_after(point, value)
            || (!moment.access.kind().spares_opaque_results()
                && self.held_by_opaque_results.contains(&loan)
                && !self
                    .loans
                    .loan(loan)
                    .lending()
                    .lent()
                    .origin()
                    .is_owned_by_the_closure()
                && self.values.is_dropped_after(point, value))
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    struct CheckedFixture;

    impl CheckedFixture {
        fn line_of(source: &LoanSource, access: &str) -> String {
            source.read_main(|facts, names| {
                facts
                    .accesses()
                    .iter()
                    .map(|met| met.written(names))
                    .find(|line| line.contains(access))
                    .unwrap_or_else(|| panic!("the loan check meets an access with `{access}`"))
            })
        }
    }

    const FIELDS_AND_ANOTHER_ROOT: &str = "(defstruct car :make string :year i64)\n\n(defn main ()\n  (local c (->car :make (str \"a\") :year 1))\n  (local d (->car :make (str \"b\") :year 2))\n  (local m (ref (:make c)))\n  (local n (ref (:make d)))\n  (set! (:year c) 3)\n  (set! (:make c) (str \"z\"))\n  (println m n))";

    #[test]
    fn the_check_meets_only_the_loans_of_the_accessed_place() {
        let source = LoanSource::new(FIELDS_AND_ANOTHER_ROOT);
        assert_eq!(
            CheckedFixture::line_of(&source, "change `c.year`"),
            "8:9 change `c.year`: no live loan"
        );
        assert_eq!(
            CheckedFixture::line_of(&source, "change `c.make`"),
            "9:9 change `c.make`: `c.make` lent at 6:17, held by `m`"
        );
    }

    #[test]
    fn the_report_lists_every_live_loan_at_an_access() {
        let source = LoanSource::new(FIELDS_AND_ANOTHER_ROOT);
        assert_eq!(
            source.line_of("change `c.year`"),
            "8:9 change `c.year`: `c.make` lent at 6:17, held by `m`; `d.make` lent at 7:17, held by `n`"
        );
    }
}
