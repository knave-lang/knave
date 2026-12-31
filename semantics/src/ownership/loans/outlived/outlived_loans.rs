use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::stored_values::{KeptBy, StoredValues};
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::loan_table::LoanTable;
use crate::ownership::loans::loans_by_root::LoansByRoot;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::scopes::scope_ending::{DroppedStorage, ScopeEnding};
use crate::ownership::loans::scopes::temporaries::lasting_temporary::LastingTemporary;
use crate::ownership::loans::value_regions::ValueRegions;
use crate::source::Span;
use crate::types::{TypedBinder, TypedExpr};

pub struct OutlivedLoan<'b> {
    pub lent: OutlivedStorage<'b>,
    pub kept: KeptBy,
}

#[derive(Clone, Copy)]
pub enum OutlivedStorage<'b> {
    Local {
        local: &'b TypedBinder,
        borrowed: Span,
    },
    Temporary(LastingTemporary<'b>),
}

impl OutlivedStorage<'_> {
    pub fn is_built_from_any(&self, temporaries: &[&TypedExpr]) -> bool {
        match self {
            Self::Local { .. } => false,
            Self::Temporary(lent) => {
                (temporaries.iter()).any(|temporary| lent.value.span.contains(temporary.span))
            }
        }
    }
}

pub struct OutlivedLoans<'b> {
    graph: &'b PointGraph,
    loans: &'b LoanTable,
    regions: &'b ValueRegions,
    lent: OnceCell<LoansByRoot>,
    stored: OnceCell<StoredValues<'b>>,
    reached: OnceCell<FxHashSet<PointId>>,
}

impl<'b> OutlivedLoans<'b> {
    pub fn new(graph: &'b PointGraph, loans: &'b LoanTable, regions: &'b ValueRegions) -> Self {
        Self {
            graph,
            loans,
            regions,
            lent: OnceCell::new(),
            stored: OnceCell::new(),
            reached: OnceCell::new(),
        }
    }

    pub fn end_a_lender_at(&self, ending: &'b ScopeEnding<'b>) -> bool {
        !self.lent_by(&ending.dropped).is_empty()
    }

    pub fn at(&self, ending: &'b ScopeEnding<'b>) -> Vec<OutlivedLoan<'b>> {
        (self.lent_by(&ending.dropped).into_iter())
            .filter_map(|(loan, lent)| {
                let kept = self.kept_after(loan, ending)?;
                Some(OutlivedLoan { lent, kept })
            })
            .filter(|_| self.is_reached(ending.point))
            .collect()
    }

    fn lent_by(&self, dropped: &DroppedStorage<'b>) -> Vec<(LoanId, OutlivedStorage<'b>)> {
        let mut lent = self.lent_by_locals(dropped);
        lent.extend(Self::lent_by_temporaries(dropped));
        lent
    }

    fn lent_by_locals(&self, dropped: &DroppedStorage<'b>) -> Vec<(LoanId, OutlivedStorage<'b>)> {
        (dropped.locals.iter())
            .flat_map(|local| self.lent_by_local(local))
            .collect()
    }

    fn lent_by_local(
        &self,
        local: &'b TypedBinder,
    ) -> impl Iterator<Item = (LoanId, OutlivedStorage<'b>)> {
        (self.lent.get_or_init(|| LoansByRoot::of(self.loans)))
            .lent_from(local.binding)
            .iter()
            .filter_map(move |loan| {
                let lent = self.loans.place(*loan)?.lending().lent();
                let borrowed = lent.span();
                (lent.ends_with(local))
                    .then_some((*loan, OutlivedStorage::Local { local, borrowed }))
            })
    }

    fn lent_by_temporaries(
        dropped: &DroppedStorage<'b>,
    ) -> impl Iterator<Item = (LoanId, OutlivedStorage<'b>)> {
        (dropped.temporaries.iter()).map(|temporary| {
            (
                temporary.loan,
                OutlivedStorage::Temporary(temporary.temporary),
            )
        })
    }

    fn is_reached(&self, point: PointId) -> bool {
        (self.reached)
            .get_or_init(|| self.graph.reachable_from(PointId::ENTRY))
            .contains(&point)
    }

    fn kept_after(&self, loan: LoanId, ending: &ScopeEnding<'_>) -> Option<KeptBy> {
        let stored = (self.stored).get_or_init(|| StoredValues::of(self.graph, self.regions));
        stored.holder_after(ending.point, loan).or_else(|| {
            (stored.reach_through(&ending.carried, loan, ending.point)).then_some(KeptBy::Value)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::OutlivedStorage;
    use crate::ownership::loans::loan_source::LoanSource;
    use crate::ownership::loans::outlived::stored_values::KeptBy;

    struct OutlivedFixture;

    impl OutlivedFixture {
        const FUNCTIONS: &str = "(def longer (rust \"if {0}.len() > {1}.len() {{ {0} }} else {{ {1} }}\" (where ('t) (fn ((ref 't str) (ref 't str)) (ref 't str)))))\n(defn f ((s (ref str))) s)\n(defn add! (v s) (push! v s))\n(defn on () (> (len \"mm\") 1))\n";

        fn outlived_in(body: &str) -> Vec<String> {
            let text = format!("{}(defn main ()\n{body})", Self::FUNCTIONS);
            LoanSource::new(&text).read_main(|facts, _| {
                (facts.outlived().loans().iter())
                    .map(|outlived| {
                        let lent = match outlived.lent {
                            OutlivedStorage::Local { .. } => "local",
                            OutlivedStorage::Temporary(_) => "temporary",
                        };
                        let kept = match outlived.kept {
                            KeptBy::Value => "given away",
                            KeptBy::Local { .. } => "stored",
                        };
                        format!("{lent} {kept}")
                    })
                    .collect()
            })
        }
    }

    #[test]
    fn a_block_gives_away_a_borrow_of_its_local() {
        assert_eq!(
            OutlivedFixture::outlived_in("(println (do (local t (str \"a\")) (f (as-str t))))"),
            ["local given away"]
        );
    }

    #[test]
    fn a_let_keeps_the_lent_locals_of_the_block_it_binds() {
        assert!(
            OutlivedFixture::outlived_in(
                "(local r (do (local t (str \"a\")) (f (as-str t)))) (println r)"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_branch_inside_a_let_drops_its_own_locals() {
        assert_eq!(
            OutlivedFixture::outlived_in(
                "(local r (if (on) (do (local t (str \"a\")) (f (as-str t))) \"z\")) (println r)"
            ),
            ["local given away"]
        );
    }

    #[test]
    fn a_let_keeps_the_temporaries_of_the_branches_it_binds() {
        assert!(
            OutlivedFixture::outlived_in(
                "(local r (if (on) (f (as-str (str \"a\"))) \"z\")) (println r)"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_let_of_a_plain_value_keeps_no_temporary_of_a_branch() {
        assert_eq!(
            OutlivedFixture::outlived_in(
                "(local r (len (if (on) (f (as-str (str \"a\"))) \"z\"))) (println r)"
            ),
            ["temporary given away"]
        );
    }

    #[test]
    fn a_function_that_stores_its_argument_keeps_the_borrow() {
        let stored = |after: &str| {
            OutlivedFixture::outlived_in(&format!(
                "(local v (vec \"a\")) (do (local t (str \"b\")) (add! v (f (as-str t)))) {after}"
            ))
        };
        assert_eq!(stored("(println (len v))"), ["local stored"]);
        assert!(stored("(println 1)").is_empty());
    }

    #[test]
    fn a_discarded_block_value_gives_nothing_away() {
        assert!(
            OutlivedFixture::outlived_in("(do (local t (str \"a\")) (f (as-str t))) (println 1)")
                .is_empty()
        );
    }

    #[test]
    fn a_new_value_ends_the_borrow_that_a_local_held() {
        let after = |next: &str| {
            OutlivedFixture::outlived_in(&format!(
                "(local r (some \"a\")) (do (local t (str \"b\")) (set! r (some (f (as-str t))))) {next} (println (some? r))"
            ))
        };
        assert_eq!(after(""), ["local stored"]);
        assert!(after("(set! r (some \"c\"))").is_empty());
    }

    #[test]
    fn a_recur_drops_the_locals_of_its_turn() {
        assert_eq!(
            OutlivedFixture::outlived_in(
                "(loop (i 0 r \"z\") (local t (str \"a\")) (println r) (when (< i 2) (recur (+ i 1) (f (as-str t)))))"
            ),
            ["local stored"]
        );
    }

    #[test]
    fn the_first_value_of_a_loop_keeps_no_temporary() {
        assert_eq!(
            OutlivedFixture::outlived_in(
                "(loop (i 0 r (f (as-str (str \"a\")))) (println r) (when (< i 2) (recur (+ i 1) \"b\")))"
            ),
            ["temporary stored"]
        );
    }

    #[test]
    fn a_template_that_binds_its_arguments_keeps_the_temporary_of_a_branch() {
        assert!(
            OutlivedFixture::outlived_in(
                "(println (longer (if (on) (f (as-str (str \"a\"))) \"z\") \"b\"))"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_new_value_read_through_a_local_leaves_the_old_borrow_behind() {
        let read = |change: &str| {
            OutlivedFixture::outlived_in(&format!(
                "(local own (str \"b\")) (println (let (r (some (f (as-str (str \"a\"))))) {change} (let (name (unwrap r)) name)))"
            ))
        };
        assert_eq!(read(""), ["temporary given away"]);
        assert!(read("(set! r (some (as-str own)))").is_empty());
    }

    #[test]
    fn a_value_read_out_of_a_borrow_leaves_the_borrow_behind() {
        assert!(
            OutlivedFixture::outlived_in(
                "(local own (str \"a\")) (println (let (o (some (as-str own))) (unwrap (deref (ref o)))))"
            )
            .is_empty()
        );
    }

    #[test]
    fn a_loop_keeps_the_temporary_that_its_first_value_borrows() {
        assert!(
            OutlivedFixture::outlived_in(
                "(loop (i 0 r (ref (str \"a\"))) (println r) (when (< i 2) (recur (+ i 1) r)))"
            )
            .is_empty()
        );
    }
}
