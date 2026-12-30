use super::access_facts::AccessFacts;
use super::body_record::BodyRecord;
use super::closure::Closure;
use super::drops::{DroppedLoans, LaterUses, RecordedDrops};
use super::holders_by_loan::HoldersByLoan;
use super::live_loan::LiveLoan;
use super::live_values::LiveValues;
use super::loan_conflict::LoanConflict;
use super::loan_holder::LoanHolder;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::loans_by_root::LoansByRoot;
use super::outlived_binder::OutlivedBinder;
use super::pending::PendingOperands;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::result_flows::ResultFlows;
use super::result_loans::ResultLoans;
use super::scope::{LastingLoans, LiveRanges, LoanScope};
use super::value_origins::ValueOrigins;
use crate::core::BindingId;

struct LiveLoanFinder<'b> {
    graph: &'b PointGraph,
    loans: &'b LoanTable,
    values: LiveValues,
    result: ResultLoans,
    lent: LoansByRoot,
    holders: HoldersByLoan,
    dropped: DroppedLoans<'b>,
    scope: LoanScope,
    lasting: LastingLoans,
    pending: &'b PendingOperands,
}

pub struct BodyFacts<'w> {
    graph: PointGraph,
    record: BodyRecord<'w>,
    drops: RecordedDrops,
}

impl<'w> BodyFacts<'w> {
    pub fn new(graph: PointGraph, record: BodyRecord<'w>, drops: RecordedDrops) -> Self {
        Self {
            graph,
            record,
            drops,
        }
    }

    pub fn closures(&self) -> &[Closure<'w>] {
        &self.record.closures
    }

    pub fn accesses_with_every_live_loan(&self) -> Vec<AccessFacts<'_>> {
        let finder = self.live_loan_finder();
        self.each_access(|facts, access| self.every_live_loan(facts, access, &finder))
    }

    pub fn result_flows(&self) -> ResultFlows<'_> {
        ResultFlows::new(
            (&self.record.loans, &self.record.regions),
            &self.record.returned,
            &self.graph,
        )
    }

    pub fn outlived_arm_binders(&self) -> &[OutlivedBinder<'w>] {
        &self.record.outlived
    }

    pub fn origins(&self) -> ValueOrigins<'_> {
        ValueOrigins::new(
            &self.record.loans,
            &self.record.regions,
            &self.record.returned,
        )
    }

    pub fn conflicts(&self) -> Vec<LoanConflict<'_>> {
        if self.record.loans.is_empty() {
            return Vec::new();
        }
        let finder = self.live_loan_finder();
        let later = LaterUses::new(&self.graph, self.drops.events(), &finder.dropped);
        self.accesses(&finder)
            .iter()
            .flat_map(|access| access.conflicts(&later))
            .collect()
    }

    fn accesses<'s>(&'s self, finder: &LiveLoanFinder<'s>) -> Vec<AccessFacts<'s>> {
        self.each_access(|facts, access| self.live_loans(facts, access, finder))
    }

    fn live_loan_finder(&self) -> LiveLoanFinder<'_> {
        let returned = self.record.regions.of_holdings(&self.record.returned);
        let holders = HoldersByLoan::of(self.record.regions.held());
        let ranges = LiveRanges::of(&self.graph, self.drops.events().doubted());
        let ended = (self.record.definitions).ended_by_a_definition(self.record.regions.held());
        LiveLoanFinder {
            graph: &self.graph,
            loans: &self.record.loans,
            scope: LoanScope::of(&ranges, &self.record, &ended),
            lasting: LastingLoans::of(&ranges, &self.record, &ended),
            pending: &self.record.pending,
            values: LiveValues::of(&ranges, &self.record.pending, holders.holding_values()),
            result: ResultLoans::of(&self.graph, &self.record.loans, &returned),
            lent: LoansByRoot::of(&self.record.loans),
            holders,
            dropped: self.dropped_loans(),
        }
    }

    fn dropped_loans(&self) -> DroppedLoans<'_> {
        let without_replacements = self.record.regions_without_replacements();
        self.drops.loans(&self.graph, without_replacements)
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
                self.record
                    .loans
                    .loan(*loan)
                    .lending()
                    .overlaps(access.place())
            });
        finder.listed(lent_from_the_place, facts, access)
    }

    fn every_live_loan<'s>(
        &'s self,
        facts: &PointFacts<'_>,
        access: &PlaceAccess,
        finder: &LiveLoanFinder<'s>,
    ) -> Vec<LiveLoan<'s>> {
        finder.listed(self.record.loans.ids(), facts, access)
    }
}

impl<'b> LiveLoanFinder<'b> {
    fn listed(
        &self,
        candidates: impl Iterator<Item = LoanId>,
        facts: &PointFacts<'_>,
        access: &PlaceAccess,
    ) -> Vec<LiveLoan<'b>> {
        let mut live: Vec<_> = candidates
            .filter_map(|loan| {
                let holder = if access.is_lent_as(loan) {
                    self.holder_since_an_earlier_pass(loan, facts.point())
                } else {
                    self.holder(loan, facts)
                };
                Some(LiveLoan::new(self.loans.loan(loan), (loan, holder?)))
            })
            .collect();
        live.sort_by_key(LiveLoan::source_order);
        live
    }

    fn holder_since_an_earlier_pass(&self, loan: LoanId, point: PointId) -> Option<LoanHolder> {
        Some(loan)
            .filter(|loan| self.scope.lasts_until_made_again(*loan))
            .and_then(|loan| self.live_holder(loan, point))
            .map(LoanHolder::EarlierPass)
    }

    fn holder(&self, loan: LoanId, facts: &PointFacts<'_>) -> Option<LoanHolder> {
        let point = facts.point();
        self.live_holder(loan, point)
            .map(LoanHolder::Value)
            .or_else(|| self.is_passed(loan, facts).then_some(LoanHolder::Call))
            .or_else(|| {
                self.result
                    .holds_at(loan, point)
                    .then_some(LoanHolder::Result)
            })
            .or_else(|| self.dropped_holder(loan, point))
    }

    fn dropped_holder(&self, loan: LoanId, point: PointId) -> Option<LoanHolder> {
        (self.dropped.value_dropped_after(point, loan)).map(LoanHolder::Dropped)
    }

    fn live_holder(&self, loan: LoanId, point: PointId) -> Option<BindingId> {
        self.holders
            .holders(loan)
            .find(|value| self.values.holds_before(point, *value))
            .filter(|_| self.scope.includes(loan, point))
            .or_else(|| self.lasting.holder(loan, point, self.graph))
    }

    fn is_passed(&self, loan: LoanId, facts: &PointFacts<'_>) -> bool {
        let point = facts.point();
        let is_pending = || {
            self.pending
                .loans()
                .keep_in_a_replacement(loan, (point, self.graph))
                && self.loans.loan(loan).may_be_pending_at(point)
        };
        facts.received().contains(&loan) || is_pending()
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
                    .accesses(&facts.live_loan_finder())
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

    #[test]
    fn a_mut_loan_made_again_is_held_since_an_earlier_pass() {
        let source = LoanSource::new(
            "(defn main ()\n  (local a (vec 1))\n  (local k (the (vec (mut (vec int))) (vec)))\n  (loop (i 0) (when (< i 2)\n    (local t (vec (mut a)))\n    (println (len k))\n    (set! k t)\n    (recur (+ i 1)))))",
        );
        assert_eq!(
            source.line_of("change `a`"),
            "5:24 change `a`: mut `a` lent at 5:24, held by `k` since an earlier pass"
        );
    }

    #[test]
    fn a_pass_that_goes_back_to_the_start_never_reaches_the_code_after_the_loop() {
        let source = LoanSource::new(
            "(defn main ()\n  (local b (vec 1))\n  (local k (the (vec (ref (vec int))) (vec)))\n  (loop (i 0) (if (< i 2)\n    (do (set! k (vec (ref b))) (push! b i) (recur (+ i 1)))\n    (set! k (vec))))\n  (println (len k)))",
        );
        assert_eq!(
            source.line_of("change `b`"),
            "5:39 change `b`: no live loan"
        );
    }
}
