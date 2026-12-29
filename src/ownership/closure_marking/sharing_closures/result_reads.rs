use std::collections::BTreeSet;

use crate::core::BindingId;
use crate::ownership::loans::PossibleBorrows;
use crate::types::{Type, TypedExpr};

pub struct ResultReads<'r> {
    borrows: PossibleBorrows<'r>,
}

impl<'r> ResultReads<'r> {
    pub fn new(borrows: PossibleBorrows<'r>) -> Self {
        Self { borrows }
    }

    pub fn may_be_kept_in(&self, ty: &Type) -> bool {
        self.borrows.may_be_in(ty)
    }

    pub fn may_be_hidden_in(&self, ty: &Type) -> bool {
        self.borrows.may_be_hidden_in(ty)
    }

    pub fn left_by(&self, value: &TypedExpr) -> BTreeSet<BindingId> {
        if self.may_be_kept_in(&value.ty) {
            self.passed_as(value)
        } else {
            BTreeSet::new()
        }
    }

    pub fn passed_as(&self, argument: &TypedExpr) -> BTreeSet<BindingId> {
        match argument.place_root() {
            Some(root) => BTreeSet::from([root]),
            None if self.may_be_kept_in(&argument.ty) => (argument.children().into_iter())
                .flat_map(|child| self.passed_as(child))
                .collect(),
            None => BTreeSet::new(),
        }
    }
}
