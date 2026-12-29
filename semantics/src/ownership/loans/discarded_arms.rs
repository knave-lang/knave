use rustc_hash::FxHashSet;

use crate::types::{TypedArm, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind};

#[derive(Default)]
pub struct DiscardedArms {
    arms: FxHashSet<*const TypedArm>,
}

impl DiscardedArms {
    pub fn include(&self, arm: &TypedArm) -> bool {
        self.arms.contains(&std::ptr::from_ref(arm))
    }

    pub fn discard_leading_values(&mut self, block: &TypedBlock) {
        let Some((_, leading)) = block.items.split_last() else {
            return;
        };
        for item in leading {
            if let TypedBodyItem::Expr(value) = item {
                self.discard(value);
            }
        }
    }

    fn discard(&mut self, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Control(control) => self.discard_branches(control),
            TypedExprKind::Call(callee, _) => {
                if let TypedExprKind::Fn(lambda) = &callee.kind {
                    self.discard_tail(&lambda.body);
                }
            }
            _ => {}
        }
    }

    fn discard_branches(&mut self, control: &TypedControl) {
        match control {
            TypedControl::Block(block) => self.discard_tail(block),
            TypedControl::If(_, then, otherwise) => {
                self.discard(then);
                self.discard(otherwise);
            }
            TypedControl::Match(matched) => {
                for arm in &matched.arms {
                    self.arms.insert(std::ptr::from_ref(arm));
                    self.discard_tail(&arm.body);
                }
            }
        }
    }

    fn discard_tail(&mut self, block: &TypedBlock) {
        if let Some(tail) = block.tail() {
            self.discard(tail);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::InstantiationReport;

    struct LeadingForm;

    impl LeadingForm {
        fn keeps_a_name(form: &str) -> bool {
            let mut fixture =
                TypedProgramFixture::new(&format!("(defn main () {form} (println \"after\"))"));
            let program = fixture.program_mut();
            OwnershipChecker::waived(program, &InstantiationReport::default());
            !program.ownership.lasting_lenders.arm_binders.is_empty()
        }
    }

    #[test]
    fn a_name_whose_borrow_a_call_uses_is_kept() {
        assert!(LeadingForm::keeps_a_name(
            "(println (match (str \"a\") (y (as-str y))))"
        ));
    }

    #[test]
    fn a_name_whose_borrow_a_local_of_a_discarded_block_uses_is_kept() {
        assert!(LeadingForm::keeps_a_name(
            "(do (local r (match (str \"a\") (y (as-str y)))) r)"
        ));
    }

    #[test]
    fn a_name_of_a_discarded_match_is_not_kept() {
        assert!(!LeadingForm::keeps_a_name(
            "(match (str \"a\") (y (as-str y)))"
        ));
    }

    #[test]
    fn a_name_of_a_match_that_ends_a_discarded_form_is_not_kept() {
        for form in [
            "(do (println 1) (match (str \"a\") (y (as-str y))))",
            "(if true (match (str \"a\") (y (as-str y))) \"b\")",
            "(if true \"b\" (match (str \"a\") (y (as-str y))))",
            "(match 1 (_ (match (str \"a\") (y (as-str y)))))",
            "((fn (n) (println n) (match (str \"a\") (y (as-str y)))) 1)",
        ] {
            assert!(!LeadingForm::keeps_a_name(form), "{form}");
        }
    }
}
