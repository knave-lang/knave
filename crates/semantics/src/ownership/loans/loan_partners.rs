use rustc_hash::FxHashMap;

use super::loan_id::LoanId;
use super::loan_table::LoanTable;

pub struct LoanPartners {
    partners: FxHashMap<LoanId, LoanId>,
}

type LoansBySource = FxHashMap<(usize, usize), Vec<LoanId>>;

impl LoanPartners {
    pub fn between(from: &LoanTable, to: &LoanTable) -> Self {
        let mut unpaired = Self::by_source(to);
        let partners = (from.ids())
            .filter_map(|loan| {
                let lending = from.loan(loan).lending();
                let candidates = unpaired.get_mut(&lending.lent().source_order())?;
                let partner = (candidates.iter())
                    .position(|candidate| to.loan(*candidate).lending() == lending)?;
                Some((loan, candidates.remove(partner)))
            })
            .collect();
        Self { partners }
    }

    pub fn of(&self, loan: LoanId) -> LoanId {
        *(self.partners.get(&loan)).expect("both walks of a body lend the same places")
    }

    fn by_source(table: &LoanTable) -> LoansBySource {
        let mut loans = LoansBySource::default();
        for loan in table.ids() {
            let source = table.loan(loan).source_order();
            loans.entry(source).or_default().push(loan);
        }
        loans
    }
}

#[cfg(test)]
mod tests {
    use super::LoanPartners;
    use crate::core::ReferenceKind;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::lending::Lending;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::ownership::loans::loan_kind::LoanKind;
    use crate::ownership::loans::loan_place::LoanPlace;
    use crate::ownership::loans::loan_table::LoanTable;
    use crate::ownership::loans::point_id::PointId;

    struct LendingFixture {
        source: LambdaSource,
    }

    impl LendingFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn main ()\n  (local v 1)\n  (local a v)\n  (local b v)\n  (println a b))",
                ),
            }
        }

        fn lending(&self, reader: &str, kind: ReferenceKind) -> Lending {
            let read = self.source.bound(reader);
            let place = LoanPlace::of(read).expect("a local is a place");
            Lending::new(place, <dyn LoanKind>::of(kind), read.span)
        }

        fn table(lendings: &[&Lending]) -> LoanTable {
            let mut table = LoanTable::default();
            for lending in lendings {
                table.record((*lending).clone(), PointId::ENTRY);
            }
            table
        }
    }

    #[test]
    fn a_loan_finds_its_partner_under_another_number() {
        let fixture = LendingFixture::new();
        let first = fixture.lending("a", ReferenceKind::Shared);
        let second = fixture.lending("b", ReferenceKind::Shared);
        let from = LendingFixture::table(&[&first, &second]);
        let to = LendingFixture::table(&[&second, &first]);
        let partners = LoanPartners::between(&from, &to);
        assert_eq!(partners.of(LoanId::Lent(0)), LoanId::Lent(1));
        assert_eq!(partners.of(LoanId::Lent(1)), LoanId::Lent(0));
    }

    #[test]
    fn a_shared_loan_is_no_partner_of_a_mutable_loan_of_the_same_place() {
        let fixture = LendingFixture::new();
        let shared = fixture.lending("a", ReferenceKind::Shared);
        let mutable = fixture.lending("a", ReferenceKind::Mutable);
        let from = LendingFixture::table(&[&shared]);
        let to = LendingFixture::table(&[&mutable, &shared]);
        let partners = LoanPartners::between(&from, &to);
        assert_eq!(partners.of(LoanId::Lent(0)), LoanId::Lent(1));
    }

    #[test]
    fn equal_loans_pair_in_order() {
        let fixture = LendingFixture::new();
        let lent = fixture.lending("a", ReferenceKind::Shared);
        let table = LendingFixture::table(&[&lent, &lent]);
        let partners = LoanPartners::between(&table, &table);
        assert_eq!(partners.of(LoanId::Lent(0)), LoanId::Lent(0));
        assert_eq!(partners.of(LoanId::Lent(1)), LoanId::Lent(1));
    }

    #[test]
    #[should_panic(expected = "both walks of a body lend the same places")]
    fn a_loan_without_a_partner_is_a_fault() {
        let fixture = LendingFixture::new();
        let lent = fixture.lending("a", ReferenceKind::Shared);
        let from = LendingFixture::table(&[&lent]);
        LoanPartners::between(&from, &LoanTable::default()).of(LoanId::Lent(0));
    }
}
