use super::borrow_holding_types::BorrowHoldingTypes;
use crate::types::owners::{LendingExpression, Loan, TemporaryScope};
use crate::types::{TypedExpr, TypedMatch, TypedPattern};

pub struct MatchedTemporaries<'r> {
    borrow_holding: &'r BorrowHoldingTypes<'r>,
}

impl<'r> MatchedTemporaries<'r> {
    pub fn new(borrow_holding: &'r BorrowHoldingTypes<'r>) -> Self {
        Self { borrow_holding }
    }

    pub fn lend_to_the_name_of(&self, matched: &TypedMatch) -> bool {
        TypedPattern::is_the_sole_name(matched) && self.lend_to(&matched.value)
    }

    fn lend_to(&self, value: &TypedExpr) -> bool {
        LendingExpression::new(value).borrowed_temporary().is_some()
            || (self.borrow_holding.include(&value.ty) && self.lend_to_a_part_of(value))
    }

    fn lend_to_a_part_of(&self, value: &TypedExpr) -> bool {
        let mut lent = false;
        LendingExpression::new(value).for_each_loan(TemporaryScope::Statement, |loan| {
            lent = lent || self.are_lent_by(loan);
        });
        lent
    }

    fn are_lent_by(&self, loan: Loan<'_>) -> bool {
        match loan {
            Loan::Temporary(_) => true,
            Loan::Operand(operand, _) | Loan::Place(operand, _) => self.lend_to(operand),
            Loan::Through(borrow) => {
                self.are_lent_by(LendingExpression::new(borrow).loan_through())
            }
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
            (defstruct numbered :id int)
            (def origin (->numbered :id 1))
            (defn name-of ((n (ref noisy))) (as-str (:name n)))
            (defn cut (s) (subs s 0 1))";

        fn keeps_the_name(part: &str) -> bool {
            Self::keeps(&format!(
                "(match (->holder :part {part} :words (vec \"a\")) (w (cut (at (:words w) 0))))"
            ))
        }

        fn keeps(value: &str) -> bool {
            let mut fixture = TypedProgramFixture::new(&format!(
                "{} (defn main () (local owned (str \"o\")) (local shown {value}) (prn shown))",
                Self::DECLARATIONS
            ));
            let program = fixture.program_mut();
            OwnershipChecker::waived(program, &InstantiationReport::default());
            !program.ownership.lasting_lenders.arm_binders.is_empty()
        }
    }

    #[test]
    fn a_name_whose_value_lends_a_temporary_is_not_kept() {
        for part in [
            "(ref (vec 1))",
            "(ref (+ 1 2))",
            "(ref (:id origin))",
            "(as-str (str \"b\"))",
            "(ref (ref (vec 1)))",
            "(some (ref (vec 1)))",
            "(ref (->noisy :name (str \"b\")))",
            "(name-of (->noisy :name (str \"b\")))",
            "(as-str (:name (ref (ref (->noisy :name (str \"b\"))))))",
        ] {
            assert!(!LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_name_whose_value_borrows_no_temporary_is_kept() {
        for part in ["1", "(ref 1)", "\"b\"", "(some \"b\")", "(ref owned)"] {
            assert!(LentToAName::keeps_the_name(part), "{part}");
        }
    }

    #[test]
    fn a_part_that_holds_no_borrow_lends_no_temporary() {
        assert!(LentToAName::keeps_the_name(
            "(len (name-of (->noisy :name (str \"b\"))))"
        ));
    }

    #[test]
    fn a_name_inside_a_pattern_is_kept_beside_a_temporary() {
        let value = "(match (pair (ref (->noisy :name (str \"b\"))) (vec \"a\")) ((pair _ w) (cut (at w 0))))";
        assert!(LentToAName::keeps(value));
    }
}
