use rustc_hash::{FxHashMap, FxHashSet};

use super::lenders_out_of_sight::LendersOutOfSight;
use super::live_ranges::LiveRanges;
use crate::core::BindingId;
use crate::ownership::loans::body_record::BodyRecord;
use crate::ownership::loans::holders_by_loan::HoldersByLoan;
use crate::ownership::loans::live_values::LiveValues;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::pending::{LoanRanges, PointRange};
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct LastingLoans {
    lasting: FxHashSet<LoanId>,
    beside_operands: LoanRanges,
    holders: HoldersByLoan,
    values: LiveValues,
}

struct ReplacedLoans<'b> {
    record: &'b BodyRecord<'b>,
    loans: &'b FxHashSet<LoanId>,
}

impl LastingLoans {
    pub fn of(ranges: &LiveRanges<'_>, record: &BodyRecord<'_>, ended: &FxHashSet<LoanId>) -> Self {
        let replaced = ReplacedLoans {
            record,
            loans: ended,
        };
        let restored = record.restored.held().map(|(_, loan)| loan);
        let lasting: FxHashSet<LoanId> = restored.chain(replaced.lent_out_of_sight()).collect();
        let beside_operands = replaced.beside_operands();
        let holders = HoldersByLoan::of(
            (record.regions_without_replacements().held())
                .chain(record.restored.held())
                .filter(|(_, loan)| lasting.contains(loan) || beside_operands.include(*loan)),
        );
        Self {
            values: LiveValues::across_replacements(
                ranges,
                &record.definitions,
                holders.holding_values(),
            ),
            lasting,
            beside_operands,
            holders,
        }
    }

    pub fn holder(&self, loan: LoanId, point: PointId) -> Option<BindingId> {
        (self.holders.holders(loan))
            .filter(|_| self.lasts_at(loan, point))
            .find(|value| self.values.holds_before(point, *value))
    }

    fn lasts_at(&self, loan: LoanId, point: PointId) -> bool {
        self.lasting.contains(&loan) || self.beside_operands.hold_at(loan, point)
    }
}

impl<'b> ReplacedLoans<'b> {
    fn lent_out_of_sight(&self) -> impl Iterator<Item = LoanId> + '_ {
        let out_of_sight = LendersOutOfSight::of(self.record);
        (self.loans.iter().copied()).filter(move |loan| {
            (self.record.loans.lender_of(*loan)).is_some_and(|lender| out_of_sight.include(lender))
        })
    }

    fn beside_operands(&self) -> LoanRanges {
        let mut by_lender: FxHashMap<BindingId, Vec<LoanId>> = FxHashMap::default();
        for loan in self.loans {
            if let Some(lender) = self.record.loans.lender_of(*loan) {
                by_lender.entry(lender).or_default().push(*loan);
            }
        }
        let mut beside = LoanRanges::default();
        for (operand, pending) in self.operands_lent_before_their_call() {
            let lender = self.record.loans.lender_of(*operand);
            for loan in lender
                .and_then(|lender| by_lender.get(&lender))
                .into_iter()
                .flatten()
            {
                beside.add(*loan, *pending);
            }
        }
        beside
    }

    fn operands_lent_before_their_call(&self) -> impl Iterator<Item = &'b (LoanId, PointRange)> {
        let record = self.record;
        (record.pending.loans().outside_replacements().iter()).filter(|(operand, pending)| {
            (record.loans.place(*operand))
                .is_some_and(|lent| lent.may_be_pending_at(pending.last()))
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    const LONGER: &str = "(type longer (where ('a) (fn ((vec (ref 'a str)) (vec (ref 'a str))) (vec (ref 'a str))))) (defn longer (x y) (if (> (len y) 0) y x))\n";

    #[test]
    fn a_replaced_loan_lasts_only_while_an_operand_of_its_lender_is_pending() {
        let source = LoanSource::new(&format!(
            "{LONGER}(defn main ()\n  (local a (str \"a\"))\n  (local x (vec (as-str a)))\n  (println (len x))\n  (local z (longer (vec (as-str a)) (do (set! x (vec \"q\")) (push! a (char \"b\")) (vec \"z\"))))\n  (println (len z))\n  (push! a (char \"c\"))\n  (println (len x)))"
        ));
        assert_eq!(
            source.line_of("6:67 change `a`"),
            "6:67 change `a`: `a` lent at 4:25, held by `x`"
        );
        assert_eq!(
            source.line_of("8:10 change `a`"),
            "8:10 change `a`: no live loan"
        );
    }

    #[test]
    fn a_replaced_loan_ends_beside_a_pending_operand_of_another_lender() {
        let source = LoanSource::new(&format!(
            "{LONGER}(defn main ()\n  (local a (str \"a\"))\n  (local b (str \"b\"))\n  (local x (vec (as-str a)))\n  (println (len x))\n  (local z (longer (vec (as-str b)) (do (set! x (vec \"q\")) (push! a (char \"b\")) (vec \"z\"))))\n  (println (len z) (len x)))"
        ));
        assert_eq!(
            source.line_of("7:67 change `a`"),
            "7:67 change `a`: no live loan"
        );
    }
}
