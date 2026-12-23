use rustc_hash::FxHashSet;

use crate::types::Type;

#[derive(Default)]
pub(super) struct PlainArrays {
    kinds: FxHashSet<ArrayKind>,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) struct ArrayKind {
    slice: Type,
    length: Option<usize>,
}

impl ArrayKind {
    pub(super) fn of_length(slice: &Type, length: usize) -> Self {
        Self {
            slice: slice.clone(),
            length: Some(length),
        }
    }

    pub(super) fn of_any_length(slice: &Type) -> Self {
        Self {
            slice: slice.clone(),
            length: None,
        }
    }

    pub(super) fn slice(&self) -> &Type {
        &self.slice
    }

    fn may_equal(&self, array: &Self) -> bool {
        self.slice == array.slice && (self.length.is_none() || self.length == array.length)
    }
}

impl PlainArrays {
    pub(super) fn add(&mut self, kinds: Vec<ArrayKind>) {
        self.kinds.extend(kinds);
    }

    pub(super) fn can_meet(&self, array: &ArrayKind) -> bool {
        self.kinds.iter().any(|plain| plain.may_equal(array))
    }
}
