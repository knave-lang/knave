use super::access_facts::AccessFacts;
use super::closure::Closure;
use super::followed_flow::FollowedFlow;
use super::holders_by_loan::HoldersByLoan;
use super::holdings::Holdings;
use super::live_loan::LiveLoan;
use super::live_values::LiveValues;
use super::loan_conflict::LoanConflict;
use super::loan_holder::LoanHolder;
use super::loan_id::LoanId;
use super::loan_reach::LoanReach;
use super::loan_scopes::LoanScopes;
use super::loan_table::LoanTable;
use super::loans_by_root::LoansByRoot;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::point_graph::PointGraph;
use super::result_loans::ResultLoans;
use super::value_flow::ValueFlow;
use super::value_origins::ValueOrigins;

struct LiveLoanFinder<'b> {
    loans: &'b LoanTable,
    values: LiveValues,
    scopes: LoanScopes,
    result: ResultLoans,
    lent: LoansByRoot,
    holders: HoldersByLoan,
}

pub struct BodyFacts<'w> {
    graph: PointGraph,
    loans: LoanTable,
    flow: ValueFlow,
    returned: Holdings,
    closures: Vec<Closure<'w>>,
}

impl<'w> BodyFacts<'w> {
    pub fn new(graph: PointGraph, loans: LoanTable, flow: ValueFlow) -> Self {
        Self {
            graph,
            loans,
            flow: flow.resolved(),
            returned: Holdings::default(),
            closures: Vec::new(),
        }
    }

    pub fn returning(self, returned: Holdings) -> Self {
        Self { returned, ..self }
    }

    pub fn with_closures(self, closures: Vec<Closure<'w>>) -> Self {
        Self { closures, ..self }
    }

    pub fn closures(&self) -> &[Closure<'w>] {
        &self.closures
    }

    pub fn accesses_with_every_live_loan(&self) -> Vec<AccessFacts<'_>> {
        let finder = self.live_loan_finder();
        self.each_access(|facts, access| self.every_live_loan(facts, access, &finder))
    }

    pub fn origins(&self) -> ValueOrigins<'_> {
        ValueOrigins::new(&self.loans, self.flow.regions(), &self.returned)
    }

    pub fn conflicts(&self) -> Vec<LoanConflict<'_>> {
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
        let returned = self.flow.regions().of_holdings(&self.returned);
        let holders = HoldersByLoan::of(self.flow.regions());
        let followed = FollowedFlow::after_a_replacement(&self.flow, &self.graph, &self.loans);
        let written = followed.iter().flat_map(FollowedFlow::written_values);
        let values = LiveValues::of(&self.graph, holders.holding_values().chain(written));
        let scopes = followed.as_ref().map_or_else(LoanScopes::default, |flow| {
            LoanScopes::of(&LoanReach {
                graph: &self.graph,
                loans: &self.loans,
                flow,
                values: &values,
            })
        });
        LiveLoanFinder {
            loans: &self.loans,
            values,
            scopes,
            result: ResultLoans::of(&self.graph, &self.loans, &returned),
            lent: LoansByRoot::of(&self.loans),
            holders,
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
        finder.listed(lent_from_the_place, facts, access)
    }

    fn every_live_loan<'s>(
        &'s self,
        facts: &PointFacts<'_>,
        access: &PlaceAccess,
        finder: &LiveLoanFinder<'s>,
    ) -> Vec<LiveLoan<'s>> {
        finder.listed(self.loans.ids(), facts, access)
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
            .filter(|loan| !access.is_lent_as(*loan))
            .filter_map(|loan| {
                Some(LiveLoan::new(
                    self.loans.loan(loan),
                    self.holder(loan, facts)?,
                ))
            })
            .collect();
        live.sort_by_key(LiveLoan::source_order);
        live
    }

    fn holder(&self, loan: LoanId, facts: &PointFacts<'_>) -> Option<LoanHolder> {
        let point = facts.point();
        self.holders
            .holders(loan)
            .chain(self.scopes.values_followed_from(loan))
            .filter(|value| self.values.holds_before(point, *value))
            .find(|value| self.scopes.include(loan, *value, point))
            .map(LoanHolder::Value)
            .or_else(|| facts.received().contains(&loan).then_some(LoanHolder::Call))
            .or_else(|| {
                self.result
                    .holds_at(loan, point)
                    .then_some(LoanHolder::Result)
            })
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
