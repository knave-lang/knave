use std::ptr;

use rustc_hash::{FxHashMap, FxHashSet};

use super::open_scope::{OpenScope, ScopeKind};
use super::temporaries::lasting_temporary::{LastingTemporary, TemporaryStorage};
use super::value_results::ValueResults;
use crate::core::BindingId;
use crate::types::{TypedBlock, TypedExpr, TypedExprKind};

pub enum ScopeNote<'n> {
    Bound(Vec<LastingTemporary<'n>>),
    Lasting(Vec<LastingTemporary<'n>>),
    Extended(Vec<LastingTemporary<'n>>),
    Repeated(&'n TypedBlock),
    Discarded(&'n TypedExpr),
    Block(&'n TypedBlock, BlockNote),
}

pub enum BlockNote {
    Joined,
    JoinedToALet,
    Lent(FxHashSet<BindingId>),
}

#[derive(Clone)]
pub enum BlockForm {
    Joined {
        owners: Option<usize>,
    },
    Lent {
        lent: FxHashSet<BindingId>,
        owners: Option<usize>,
    },
}

#[derive(Clone, Copy)]
pub struct LastingHome {
    pub scope: usize,
    pub storage: TemporaryStorage,
}

#[derive(Default)]
pub struct ScopeNotes {
    lasting: FxHashMap<*const TypedExpr, LastingHome>,
    forms: FxHashMap<*const TypedBlock, BlockForm>,
    discarded: FxHashSet<*const TypedExpr>,
    repeated: FxHashSet<*const TypedExpr>,
}

impl BlockNote {
    fn form_in(self, scope: &OpenScope<'_>) -> BlockForm {
        match self {
            Self::Joined => BlockForm::Joined {
                owners: scope.homes.owners,
            },
            Self::JoinedToALet => BlockForm::Joined {
                owners: scope.owners_of_a_let(),
            },
            Self::Lent(lent) => BlockForm::Lent {
                lent,
                owners: scope.owners_of_a_let(),
            },
        }
    }
}

impl ScopeNotes {
    pub fn add(&mut self, note: ScopeNote<'_>, scope: &OpenScope<'_>) {
        match note {
            ScopeNote::Bound(_) if scope.kind == ScopeKind::Joined => {}
            ScopeNote::Bound(temporaries) => self.keep_lifted(temporaries, scope.owners_of_a_let()),
            ScopeNote::Lasting(temporaries) => self.keep_lifted(temporaries, scope.homes.owners),
            ScopeNote::Extended(temporaries) => self.keep(temporaries, scope.homes.locals),
            ScopeNote::Repeated(body) => self.repeat(body),
            ScopeNote::Discarded(value) => self.discard(value),
            ScopeNote::Block(block, note) => self.form(block, note.form_in(scope)),
        }
    }

    pub fn home_of(&self, temporary: &TypedExpr) -> Option<LastingHome> {
        self.lasting.get(&ptr::from_ref(temporary)).copied()
    }

    pub fn names(&self, value: &TypedExpr) -> bool {
        (self.home_of(value)).is_some_and(|home| home.storage == TemporaryStorage::Owner)
    }

    pub fn form_of(&self, block: &TypedBlock) -> Option<BlockForm> {
        self.forms.get(&ptr::from_ref(block)).cloned()
    }

    pub fn discards(&self, value: &TypedExpr) -> bool {
        self.discarded.contains(&ptr::from_ref(value))
    }

    pub fn repeats_after(&self, tail: &TypedExpr) -> bool {
        self.repeated.contains(&ptr::from_ref(tail))
    }

    fn keep_lifted(&mut self, temporaries: Vec<LastingTemporary<'_>>, owners: Option<usize>) {
        if let Some(scope) = owners {
            self.keep(temporaries, scope);
        }
    }

    fn keep(&mut self, temporaries: Vec<LastingTemporary<'_>>, scope: usize) {
        for LastingTemporary { value, storage } in temporaries {
            let home = LastingHome { scope, storage };
            (self.lasting.entry(value))
                .and_modify(|known| known.scope = known.scope.min(scope))
                .or_insert(home);
        }
    }

    fn repeat(&mut self, body: &TypedBlock) {
        if let Some(tail) = body.tail() {
            self.repeat_tail(tail);
        }
    }

    fn repeat_tail(&mut self, tail: &TypedExpr) {
        self.repeated.insert(ptr::from_ref(tail));
        if let TypedExprKind::Control(control) = &tail.kind {
            for result in control.results() {
                self.repeat_tail(result);
            }
        }
    }

    fn form(&mut self, block: &TypedBlock, form: BlockForm) {
        self.forms.insert(ptr::from_ref(block), form);
    }

    fn discard(&mut self, value: &TypedExpr) {
        self.discarded.insert(ptr::from_ref(value));
        for result in ValueResults::of(value) {
            self.discard(result);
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
