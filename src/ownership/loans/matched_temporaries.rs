use super::borrow_holding_types::BorrowHoldingTypes;
use super::loan_place::LoanPlace;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope};
use crate::types::{TypedExpr, TypedMatch, TypedPattern};

pub struct MatchedTemporaries<'r, 'w> {
    borrow_holding: &'r BorrowHoldingTypes<'r>,
    found: Vec<&'w TypedExpr>,
}

impl<'r, 'w> MatchedTemporaries<'r, 'w> {
    pub fn lent_to_the_name_of(
        matched: &'w TypedMatch,
        borrow_holding: &'r BorrowHoldingTypes<'r>,
    ) -> Vec<&'w TypedExpr> {
        let mut search = Self {
            borrow_holding,
            found: Vec::new(),
        };
        if TypedPattern::is_the_sole_name(matched) {
            search.operand(&matched.value);
        }
        search.found
    }

    fn operand(&mut self, operand: &'w TypedExpr) {
        match LendingExpression::new(operand).borrowed_temporary() {
            Some(temporary) => self.keep(temporary),
            None => self.visit(operand),
        }
    }

    fn keep(&mut self, temporary: &'w TypedExpr) {
        self.found.push(LoanPlace::owner_at_the_root(temporary));
        self.operand(temporary);
    }

    fn visit(&mut self, value: &'w TypedExpr) {
        if self.borrow_holding.include(&value.ty) {
            LendingExpression::new(value)
                .for_each_loan(TemporaryScope::Statement, |loan| self.take(loan));
        }
    }

    fn take(&mut self, loan: Loan<'w>) {
        match loan {
            Loan::Temporary(temporary) => self.keep(temporary),
            Loan::Operand(operand, _) | Loan::Place(operand, _) => self.operand(operand),
            Loan::Through(borrow) => self.take(LendingExpression::new(borrow).loan_through()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::types::{InstantiationReport, TypedProgramFixture};

    struct LentToAName;

    impl LentToAName {
        const DECLARATIONS: &str = "
            (defstruct noisy :name string)
            (impl destructor noisy (drop (self) (println (:name self))))
            (defstruct (holder a) :part a :words (vec str))
            (defstruct titled :title string :by noisy)
            (defn name-of ((n (ref noisy))) (as-str (:name n)))
            (defn cut (s) (subs s 0 1))";

        fn keeps_the_name(part: &str) -> bool {
            Self::keeps(&format!(
                "(match (->holder :part {part} :words (vec \"a\")) (w (cut (at (:words w) 0))))"
            ))
        }

        fn keeps(value: &str) -> bool {
            let mut fixture = TypedProgramFixture::new(&format!(
                "{} (defn main () (local shown {value}) (prn shown))",
                Self::DECLARATIONS
            ));
            let program = fixture.program_mut();
            OwnershipChecker::waived(program, &InstantiationReport::default());
            !program.ownership.lasting_lenders.arm_binders.is_empty()
        }
    }

    #[test]
    fn a_name_may_need_temporaries_without_a_destructor() {
        for part in [
            "(ref (vec 1))",
            "(as-str (str \"b\"))",
            "(ref (ref (vec 1)))",
            "(some (ref (->holder :part (ref (vec 1)) :words (vec \"b\"))))",
        ] {
            assert!(LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_name_that_needs_a_temporary_with_a_destructor_is_not_kept() {
        for part in [
            "(ref (->noisy :name (str \"b\")))",
            "(name-of (->noisy :name (str \"b\")))",
            "(ref (ref (->noisy :name (str \"b\"))))",
            "(ref (->holder :part (ref (->noisy :name (str \"b\"))) :words (vec \"b\")))",
            "(ref (:title (->titled :title (str \"b\") :by (->noisy :name (str \"c\")))))",
            "(as-str (:name (ref (ref (->noisy :name (str \"b\"))))))",
        ] {
            assert!(!LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_value_that_holds_no_borrow_needs_no_temporary() {
        assert!(LentToAName::keeps_the_name(
            "(len (name-of (->noisy :name (str \"b\"))))"
        ));
    }

    #[test]
    fn a_name_inside_a_pattern_needs_no_temporary() {
        let value = "(match (pair (ref (->noisy :name (str \"b\"))) (vec \"a\")) ((pair _ w) (cut (at w 0))))";
        assert!(LentToAName::keeps(value));
    }
}
