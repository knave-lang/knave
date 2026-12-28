use std::ptr;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{TypedBlock, TypedExpr, TypedExprKind, TypedLambda};

pub enum ScopeNote<'n> {
    Lasting(Vec<&'n TypedExpr>),
    Extended(Vec<&'n TypedExpr>),
    Discarded(&'n TypedExpr),
    Joined(&'n TypedBlock),
    Lent(&'n TypedBlock, FxHashSet<BindingId>),
}

#[derive(Clone)]
pub enum BlockForm {
    Joined,
    Lent(FxHashSet<BindingId>),
}

#[derive(Default)]
pub struct ScopeNotes {
    owners: FxHashMap<*const TypedExpr, usize>,
    forms: FxHashMap<*const TypedBlock, BlockForm>,
    discarded: FxHashSet<*const TypedExpr>,
}

impl ScopeNotes {
    pub fn add(&mut self, note: ScopeNote<'_>, home: usize) {
        match note {
            ScopeNote::Lasting(temporaries) | ScopeNote::Extended(temporaries) => {
                for temporary in temporaries {
                    self.owners.entry(temporary).or_insert(home);
                }
            }
            ScopeNote::Discarded(value) => self.discard(value),
            ScopeNote::Joined(block) => self.form(block, BlockForm::Joined),
            ScopeNote::Lent(block, lent) => self.form(block, BlockForm::Lent(lent)),
        }
    }

    pub fn owner_of(&self, temporary: &TypedExpr) -> Option<usize> {
        self.owners.get(&ptr::from_ref(temporary)).copied()
    }

    pub fn form_of(&self, block: &TypedBlock) -> Option<BlockForm> {
        self.forms.get(&ptr::from_ref(block)).cloned()
    }

    pub fn discards(&self, value: &TypedExpr) -> bool {
        self.discarded.contains(&ptr::from_ref(value))
    }

    fn form(&mut self, block: &TypedBlock, form: BlockForm) {
        self.forms.insert(ptr::from_ref(block), form);
    }

    fn discard(&mut self, value: &TypedExpr) {
        self.discarded.insert(ptr::from_ref(value));
        for result in Self::results_of(value) {
            self.discard(result);
        }
    }

    fn results_of(value: &TypedExpr) -> Vec<&TypedExpr> {
        match &value.kind {
            TypedExprKind::Control(control) => control.results(),
            TypedExprKind::Call(callee, _) => TypedLambda::inlinable_literal(callee)
                .and_then(|lambda| lambda.body.tail())
                .into_iter()
                .collect(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::OwnershipChecker;
    use crate::types::{InstantiationReport, TypedProgramFixture};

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
