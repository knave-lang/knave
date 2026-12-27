use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use crate::types::{
    Borrow, PassedCall, PositionTie, Type, TypedArgument, TypedBinder, TypedBlock, TypedControl,
    TypedExpr, TypedExprKind, TypedStructExpr,
};

pub struct CertainBorrow<'r> {
    binder: &'r TypedBinder,
    rules: &'r LoanRules<'r>,
}

impl<'r> CertainBorrow<'r> {
    pub fn new(binder: &'r TypedBinder, rules: &'r LoanRules<'r>) -> Self {
        Self { binder, rules }
    }

    pub fn leaves(&self, body: &TypedBlock) -> bool {
        body.tail().is_some_and(|tail| self.is_in(tail))
    }

    fn is_in(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Borrow(_, place) => self.lends(place),
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => {
                value.ty.is_reference()
                    && !self.rules.stored_references().are_read_through(value)
                    && self.lends(value)
            }
            TypedExprKind::Control(control) => self.leaves_a_branch_of(control),
            _ => PassedCall::of(value).is_some_and(|call| self.is_in_the_result_of(call)),
        }
    }

    fn lends(&self, place: &TypedExpr) -> bool {
        LoanPlace::of(place).is_some_and(|place| place.is_part_of(self.binder))
    }

    fn leaves_a_branch_of(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.leaves(block),
            TypedControl::If(_, then, otherwise) => self.is_in(then) || self.is_in(otherwise),
            TypedControl::Match(matched) => matched.arms.iter().any(|arm| self.leaves(&arm.body)),
        }
    }

    fn is_in_the_result_of(&self, call: PassedCall<'_>) -> bool {
        self.rules.ties().of(call).is_some_and(|ties| {
            (call.arguments.iter().enumerate()).any(|(position, argument)| {
                let tie = ties.tie_at(position);
                matches!(tie, Some(PositionTie::Lent | PositionTie::LentOutermost))
                    && self.is_all_that_is_borrowed_by(argument)
            })
        })
    }

    fn is_all_that_is_borrowed_by(&self, argument: &TypedArgument) -> bool {
        let value = &argument.value;
        match (argument.borrow, &value.ty) {
            (Borrow::Shared | Borrow::Mutable, place) => {
                self.holds_no_borrow(place) && self.lends(value)
            }
            (_, Type::Ref(_, referent) | Type::Mut(_, referent)) => {
                (referent.is_held_as_view() || self.holds_no_borrow(referent)) && self.is_in(value)
            }
            _ => false,
        }
    }

    fn holds_no_borrow(&self, ty: &Type) -> bool {
        !self.rules.borrow_holding_types().include(ty)
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::types::{InstantiationReport, TypedProgramFixture};

    struct NoisyArm;

    impl NoisyArm {
        const DECLARATIONS: &str = "
            (defstruct noisy :name string :words (vec str))
            (impl destructor noisy (drop (self) (println (:name self))))
            (defstruct plain :of noisy :title string)
            (defn name-of ((n (ref string))) (as-str n))
            (defn owner-name ((n (ref noisy))) (as-str (:name n)))
            (defn renamed! ((n (mut noisy))) (set! (:name n) (str \"b\")) (as-str (:name n)))
            (defn cut (s) (subs s 0 1))
            (defn longer ((left (ref str)) (right (ref str))) (if (> (len left) 1) left right))";

        fn keeps_its_value(body: &str) -> bool {
            Self::keeps_a_value("(->noisy :name (str \"a\") :words (vec \"b\"))", body)
        }

        fn keeps_a_value(matched: &str, body: &str) -> bool {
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
    fn a_borrow_of_a_field_certainly_leaves() {
        assert!(NoisyArm::keeps_its_value("(ref (:name n))"));
    }

    #[test]
    fn a_tied_call_of_a_field_certainly_leaves() {
        assert!(NoisyArm::keeps_its_value("(name-of (:name n))"));
        assert!(NoisyArm::keeps_its_value(
            "(longer \"b\" (as-str (:name n)))"
        ));
    }

    #[test]
    fn a_borrow_in_one_branch_certainly_leaves() {
        assert!(NoisyArm::keeps_its_value(
            "(if true (as-str (:name n)) \"b\")"
        ));
        assert!(NoisyArm::keeps_its_value(
            "(if true \"b\" (as-str (:name n)))"
        ));
        assert!(NoisyArm::keeps_its_value(
            "(match 1 (1 \"b\") (_ (as-str (:name n))))"
        ));
        assert!(NoisyArm::keeps_its_value(
            "(do (println 1) (as-str (:name n)))"
        ));
    }

    #[test]
    fn a_call_tied_to_a_value_that_holds_a_borrow_leaves_the_borrow_in_doubt() {
        assert!(!NoisyArm::keeps_its_value("(owner-name n)"));
        assert!(!NoisyArm::keeps_its_value("(cut (at (:words n) 0))"));
    }

    #[test]
    fn a_borrow_that_goes_through_a_pair_is_in_doubt() {
        let body = "(let-match ((pair _ b) (pair (as-str (:name n)) \"b\")) b)";
        assert!(!NoisyArm::keeps_its_value(body));
    }

    #[test]
    fn a_value_without_a_destructor_needs_no_certain_borrow() {
        assert!(NoisyArm::keeps_a_value("(vec \"a\")", "(cut (at n 0))"));
    }

    #[test]
    fn a_name_inside_a_pattern_on_a_reference_is_not_kept() {
        let whole = "(let-match ((pair a _) (ref (pair (str \"a\") 1))) (as-str a))";
        assert!(!NoisyArm::keeps_a_value("1", whole));
    }

    #[test]
    fn a_reference_that_an_arm_passes_to_a_call_is_not_kept() {
        assert!(!NoisyArm::keeps_its_value(
            "(match (mut n) (m (renamed! m)))"
        ));
    }
}
