use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::destroyed_holders::DestroyedHolders;
use super::part_labels::PartLabels;
use crate::core::{BindingId, FieldLabel};
use crate::types::{FieldPlace, TypeDeclarations, TypedExpr};

pub struct UndividedValues<'a> {
    types: &'a TypeDeclarations,
    destroyed: &'a FxHashSet<BindingId>,
}

pub struct UndividedValue {
    pub owner: BindingId,
    pub depth: usize,
    pub labels_inside: Vec<FieldLabel>,
}

impl<'a> UndividedValues<'a> {
    pub fn new(types: &'a TypeDeclarations, destroyed: &'a FxHashSet<BindingId>) -> Self {
        Self { types, destroyed }
    }

    pub fn types(&self) -> &'a TypeDeclarations {
        self.types
    }

    pub fn around_part(
        &self,
        place: &FieldPlace,
        read: &TypedExpr,
        part: &[Rc<str>],
    ) -> Option<UndividedValue> {
        if self.destroyed.is_empty() {
            return None;
        }
        let holders = DestroyedHolders::new(self.types, self.destroyed);
        Self::around_place(&holders, place).or_else(|| {
            let value = self.inside_read(&holders, read, part)?;
            Some(UndividedValue {
                depth: place.path.len() + value.depth,
                ..value
            })
        })
    }

    fn around_place(holders: &DestroyedHolders<'_>, place: &FieldPlace) -> Option<UndividedValue> {
        let outermost = holders.around_place(place)?.into_iter().next()?;
        Some(UndividedValue {
            owner: outermost.owner,
            depth: outermost.depth,
            labels_inside: Vec::new(),
        })
    }

    fn inside_read(
        &self,
        holders: &DestroyedHolders<'_>,
        read: &TypedExpr,
        part: &[Rc<str>],
    ) -> Option<UndividedValue> {
        let outermost = holders.inside_value(&read.ty, part)?.into_iter().next()?;
        let labels = PartLabels::new(self.types, read.span);
        Some(UndividedValue {
            owner: outermost.owner,
            depth: outermost.depth,
            labels_inside: labels.along(&read.ty, &part[..outermost.depth]),
        })
    }
}
