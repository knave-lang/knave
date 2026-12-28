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
