use rustc_hash::FxHashSet;

use super::constructed_values::ConstructedValues;
use crate::types::{Type, TypedExpr};

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct PlainArrays {
    kinds: FxHashSet<ArrayKind>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ArrayKind {
    slice: Type,
    length: usize,
}

impl ArrayKind {
    fn of(values: &ConstructedValues<'_>, array: &TypedExpr) -> Option<Self> {
        Some(Self {
            length: values.array_length(array)?,
            slice: array.ty.without_written_lifetimes(),
        })
    }
}

impl PlainArrays {
    pub(super) fn add(&mut self, values: &ConstructedValues<'_>, array: &TypedExpr) {
        self.kinds.extend(ArrayKind::of(values, array));
    }

    pub(super) fn include(&self, values: &ConstructedValues<'_>, value: &TypedExpr) -> bool {
        !self.kinds.is_empty()
            && ArrayKind::of(values, value).is_some_and(|kind| self.kinds.contains(&kind))
    }
}
