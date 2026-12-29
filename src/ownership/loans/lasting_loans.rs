use rustc_hash::{FxHashMap, FxHashSet};

use super::kept_loans::KeptLoans;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::point_graph::PointGraph;
use super::point_id::PointId;

pub struct LastingLoans {
    points: FxHashMap<LoanId, FxHashSet<PointId>>,
}

impl LastingLoans {
    pub fn of(graph: &PointGraph, loans: &LoanTable, kept: &KeptLoans) -> Self {
        Self {
            points: (kept.ids())
                .map(|id| {
                    let loan = loans.loan(id);
                    let owner = loan.lending().lent().root();
                    let ends = |point| graph.defines(point, owner) || kept.end_for(owner, point);
                    (id, graph.reached_before(loan.made_at(), ends))
                })
                .collect(),
        }
    }

    pub fn hold_at(&self, loan: LoanId, point: PointId) -> bool {
        (self.points.get(&loan)).is_some_and(|points| points.contains(&point))
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    struct LastingFixture;

    impl LastingFixture {
        fn printing_after(body: &str) -> String {
            Self::source(body).line_of("borrow `tin`")
        }

        fn source(body: &str) -> LoanSource {
            LoanSource::new(&format!(
                "(defstruct (tin a) :item a)
                 (type go! (fn ((mut (tin (option (ref str)))) (option (ref str)))
                   (pair (ref (option (ref str))) (option (ref str)))))
                 (defn go! (tin next)
                   (set! (:item tin) next)
                   (pair (:item tin) next))
                 (defn main ()
                   (local tin (->tin (some \"a\")))
                   {body})"
            ))
        }
    }

    #[test]
    fn a_result_that_shares_the_lifetime_of_the_content_keeps_the_owner_lent() {
        let line = LastingFixture::printing_after("(prn (go! tin (some \"b\"))) (prn tin)");
        assert!(line.ends_with("kept since an earlier call"), "{line}");
    }

    #[test]
    fn an_owner_that_is_overwritten_is_lent_no_longer() {
        let line = LastingFixture::printing_after(
            "(prn (go! tin (some \"b\"))) (set! tin (->tin (some \"c\"))) (prn tin)",
        );
        assert!(line.ends_with("no live loan"), "{line}");
    }

    #[test]
    fn an_owner_that_is_overwritten_later_is_still_lent_before() {
        let line = LastingFixture::printing_after(
            "(prn (go! tin (some \"b\"))) (prn tin) (set! tin (->tin (some \"c\")))",
        );
        assert!(line.ends_with("kept since an earlier call"), "{line}");
    }

    #[test]
    fn a_written_borrow_keeps_its_owner_lent() {
        let line = LastingFixture::printing_after("(prn (go! (mut tin) (some \"b\"))) (prn tin)");
        assert!(line.ends_with("kept since an earlier call"), "{line}");
    }

    #[test]
    fn a_text_that_the_owner_held_is_free_after_the_call() {
        let source = LastingFixture::source(
            "(local text (str \"c\"))
             (local held (->tin (some (as-str text))))
             (prn (go! held (some \"b\")))
             (set! text (str \"d\"))",
        );
        let line = source.line_of("change `text`");
        assert!(!line.contains("`text` lent"), "{line}");
    }

    #[test]
    fn a_call_in_a_loop_meets_the_loan_of_its_earlier_round() {
        let source = LastingFixture::source(
            "(loop (count 0)
               (if (< count 2) (do (prn (go! tin (some \"b\"))) (recur (+ count 1))) (prn count)))",
        );
        let line = source.line_of("change `tin`:");
        assert!(line.ends_with("kept since an earlier call"), "{line}");
    }
}
