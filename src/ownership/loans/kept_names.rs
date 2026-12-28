use super::borrow_holding_types::BorrowHoldingTypes;
use super::matched_temporaries::MatchedTemporaries;
use super::outlived_binder::OutlivedBinder;
use crate::types::owners::PlainDrop;
use crate::types::{TypedArm, TypedBinder, TypedMatch, TypedProgram};

pub struct KeptNames<'r> {
    plain: &'r PlainDrop<'r>,
    temporaries: MatchedTemporaries<'r>,
}

impl<'r> KeptNames<'r> {
    pub fn new(
        program: &'r TypedProgram,
        plain: &'r PlainDrop<'r>,
        borrow_holding: &'r BorrowHoldingTypes<'r>,
    ) -> Self {
        Self {
            plain,
            temporaries: MatchedTemporaries::new(program, borrow_holding),
        }
    }

    pub fn of_arm<'m>(&self, matched: &'m TypedMatch, arm: &'m TypedArm) -> Vec<&'m TypedBinder> {
        let mut binders = matched.stored_binders(arm);
        binders.retain(|binder| self.admit(&OutlivedBinder::new(binder, matched)));
        binders
    }

    pub fn admit(&self, outlived: &OutlivedBinder<'_>) -> bool {
        self.plain.is_plain(&outlived.binder().ty)
            && !(self.temporaries).may_be_lent_to_the_name_of(outlived.matched())
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::types::{InstantiationReport, TypedProgramFixture};

    struct LendingArm;

    impl LendingArm {
        const DECLARATIONS: &str = "
            (defstruct noisy :name string :words (vec str))
            (impl destructor noisy (drop (self) (println (:name self))))
            (defstruct plain :name string)
            (defn name-of ((n (ref string))) (as-str n))
            (defn renamed! ((n (mut noisy))) (set! (:name n) (str \"b\")) (as-str (:name n)))
            (defn cut (s) (subs s 0 1))";

        fn keeps_the_name_of(matched: &str, body: &str) -> bool {
            let mut fixture = TypedProgramFixture::new(&format!(
                "{} (defn main () (local shown (match {matched} (n {body}))) (prn shown))",
                Self::DECLARATIONS
            ));
            let program = fixture.program_mut();
            OwnershipChecker::waived(program, &InstantiationReport::default());
            !program.ownership.lasting_lenders.arm_binders.is_empty()
        }
    }

    #[test]
    fn a_value_without_a_destructor_is_kept() {
        let plain = "(->plain :name (str \"a\"))";
        assert!(LendingArm::keeps_the_name_of(plain, "(ref (:name n))"));
        assert!(LendingArm::keeps_the_name_of(plain, "(name-of (:name n))"));
        assert!(LendingArm::keeps_the_name_of(
            "(vec (str \"a\"))",
            "(cut (as-str (at n 0)))"
        ));
    }

    #[test]
    fn a_value_with_a_destructor_is_not_kept() {
        let noisy = "(->noisy :name (str \"a\") :words (vec \"b\"))";
        for body in [
            "(ref (:name n))",
            "(name-of (:name n))",
            "(cut (at (:words n) 0))",
        ] {
            assert!(!LendingArm::keeps_the_name_of(noisy, body), "{body}");
        }
    }

    #[test]
    fn a_part_with_a_destructor_is_not_kept() {
        let part = "(pair 1 (->noisy :name (str \"a\") :words (vec \"b\")))";
        assert!(!LendingArm::keeps_the_name_of(part, "(ref n)"));
    }

    #[test]
    fn a_name_inside_a_pattern_on_a_reference_is_not_kept() {
        let whole = "(let-match ((pair a _) (ref (pair (str \"a\") 1))) (as-str a))";
        assert!(!LendingArm::keeps_the_name_of("1", whole));
    }

    #[test]
    fn a_reference_that_an_arm_passes_to_a_call_is_not_kept() {
        let noisy = "(->noisy :name (str \"a\") :words (vec \"b\"))";
        assert!(!LendingArm::keeps_the_name_of(
            noisy,
            "(match (mut n) (m (renamed! m)))"
        ));
    }
}
