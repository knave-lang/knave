use super::inner_block::InnerBlock;
use crate::ownership::loans::KeptNames;
use crate::types::{
    CopyRules, ReturnedValues, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct LentArmNames<'a> {
    program: &'a TypedProgram,
    copy: &'a CopyRules<'a>,
    kept: KeptNames<'a>,
}

impl<'a> LentArmNames<'a> {
    pub fn new(program: &'a TypedProgram, copy: &'a CopyRules<'a>, kept: KeptNames<'a>) -> Self {
        Self {
            program,
            copy,
            kept,
        }
    }

    pub fn leave_a_call_of(&self, closure: &TypedLambda, inner: &InnerBlock<'_>) -> bool {
        self.gives_a_borrow(closure) && self.are_all_that_would_move_into(closure, inner)
    }

    fn gives_a_borrow(&self, closure: &TypedLambda) -> bool {
        let mut gives_one = false;
        ReturnedValues::new(self.program).visit_values(closure, |value| {
            gives_one |= self.program.type_holds_borrow(&value.ty) && !Self::is_literal(value);
        });
        gives_one
    }

    fn is_literal(value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_)))
    }

    fn are_all_that_would_move_into(&self, closure: &TypedLambda, inner: &InnerBlock<'_>) -> bool {
        let mut moving = inner.binders_captured_by(closure);
        moving.retain(|binder| !self.copy.is_copy(&binder.ty));
        let kept = inner.names_kept_by(&self.kept);
        !moving.is_empty()
            && (moving.iter()).all(|binder| kept.iter().any(|name| name.binding == binder.binding))
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use crate::ownership::closure_marking::ClosureMarking;
    use crate::ownership::lambda_source::LambdaSource;

    struct ArmClosure;

    impl ArmClosure {
        const DECLARATIONS: &str = "
            (defstruct noisy :name string)
            (impl destructor noisy (drop (self) (println (:name self))))";

        fn takes_its_captures(matched: &str, arm: &str) -> bool {
            let mut source = LambdaSource::new(&format!(
                "{} (defn main () (local held (match {matched} (y {arm} made))) (println (held)))",
                Self::DECLARATIONS
            ));
            ClosureMarking::new(&FxHashSet::default()).after_sinking(source.program_mut());
            source.lambda("made").facts.is_move()
        }
    }

    #[test]
    fn a_closure_that_gives_a_borrow_of_a_kept_name_borrows_it() {
        for body in ["(as-str y)", "(if (= (len y) 1) \"b\" (as-str y))"] {
            let arm = format!("(local made (fn () {body}))");
            assert!(
                !ArmClosure::takes_its_captures("(str \"a\")", &arm),
                "{body}"
            );
        }
    }

    #[test]
    fn a_closure_that_gives_no_borrow_of_a_kept_name_takes_it() {
        for body in ["(len y)", "(do (println y) \"b\")"] {
            let arm = format!("(local made (fn () {body}))");
            assert!(
                ArmClosure::takes_its_captures("(str \"a\")", &arm),
                "{body}"
            );
        }
    }

    #[test]
    fn a_closure_copies_a_name_that_holds_a_reference() {
        assert!(ArmClosure::takes_its_captures(
            "\"a\"",
            "(local made (fn () y))"
        ));
    }

    #[test]
    fn a_closure_takes_a_name_that_may_run_a_destructor() {
        assert!(ArmClosure::takes_its_captures(
            "(->noisy :name (str \"a\"))",
            "(local made (fn () (as-str (:name y))))"
        ));
    }

    #[test]
    fn a_closure_takes_a_kept_name_beside_a_local_of_the_arm() {
        assert!(ArmClosure::takes_its_captures(
            "(str \"a\")",
            "(local own (str \"b\")) (local made (fn () (println own) (as-str y)))"
        ));
    }
}
