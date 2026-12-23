use super::access_facts::AccessFacts;
use super::body_record::BodyRecord;
use super::closure::Closure;
use super::live_loan::LiveLoan;
use super::live_loan_finder::LiveLoanFinder;
use super::loan_conflict::LoanConflict;
use super::outliving_loans::OutlivingLoans;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::value_origins::ValueOrigins;

pub struct BodyFacts<'w> {
    record: BodyRecord<'w>,
}

impl<'w> BodyFacts<'w> {
    pub fn new(record: BodyRecord<'w>) -> Self {
        Self { record }
    }

    pub fn closures(&self) -> &[Closure<'w>] {
        &self.record.body.closures
    }

    pub fn passes_a_field(&self) -> bool {
        self.record.body.passes_a_field()
    }

    pub fn accesses_with_every_live_loan(&self) -> Vec<AccessFacts<'_>> {
        let finder = LiveLoanFinder::of(&self.record);
        self.each_access(|facts, access| self.every_live_loan(facts, access, &finder))
    }

    pub fn origins(&self) -> ValueOrigins<'_> {
        ValueOrigins::new(
            &self.record.loans,
            &self.record.regions,
            &self.record.returned,
        )
    }

    pub fn outliving(&self) -> OutlivingLoans<'_> {
        OutlivingLoans::of(&self.record)
    }

    pub fn conflicts(&self) -> Vec<LoanConflict<'_>> {
        if self.record.loans.is_empty() {
            return Vec::new();
        }
        self.accesses()
            .iter()
            .flat_map(|access| access.conflicts(&self.record.graph))
            .collect()
    }

    fn accesses(&self) -> Vec<AccessFacts<'_>> {
        let finder = LiveLoanFinder::of(&self.record);
        self.each_access(|facts, access| self.live_loans(facts, access, &finder))
    }

    fn each_access<'s>(
        &'s self,
        live_loans: impl Fn(&PointFacts<'s>, &'s PlaceAccess) -> Vec<LiveLoan<'s>>,
    ) -> Vec<AccessFacts<'s>> {
        self.record
            .graph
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
            .lent_from(access.place().root())
            .iter()
            .copied()
            .filter(|loan| {
                let lending = self.record.loans.loan(*loan).lending();
                lending.is_some_and(|lending| lending.overlaps(access.place()))
            });
        finder.listed(lent_from_the_place, facts, access)
    }

    fn every_live_loan<'s>(
        &'s self,
        facts: &PointFacts<'_>,
        access: &PlaceAccess,
        finder: &LiveLoanFinder<'s>,
    ) -> Vec<LiveLoan<'s>> {
        let lent_places = self.record.loans.lent_roots().map(|(loan, _)| loan);
        finder.listed(lent_places, facts, access)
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
