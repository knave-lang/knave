use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::part_labels::PartLabels;
use super::part_types::PartTypes;
use crate::core::{BindingId, FieldLabel};
use crate::types::{FieldPlace, Type, TypeDeclarations, TypedExpr};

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
        self.around_place(place).or_else(|| {
            let value = self.inside_place(&read.ty, part)?;
            let labels = PartLabels::new(self.types, read.span);
            Some(UndividedValue {
                depth: place.path.len() + value.depth,
                labels_inside: labels.along(&read.ty, &part[..value.depth]),
                ..value
            })
        })
    }

    fn around_place(&self, place: &FieldPlace) -> Option<UndividedValue> {
        let parts = PartTypes::new(self.types);
        self.outermost(place.root_type, &place.path, |owner, label| {
            parts.at(owner, label)
        })
    }

    fn inside_place(&self, place_type: &Type, part: &[Rc<str>]) -> Option<UndividedValue> {
        let parts = PartTypes::new(self.types);
        self.outermost(place_type, part, |owner, name| parts.named(owner, name))
    }

    fn outermost<Step>(
        &self,
        whole: &Type,
        steps: &[Step],
        part_at: impl Fn(&Type, &Step) -> Option<Type>,
    ) -> Option<UndividedValue> {
        let mut holder = whole.clone();
        for (depth, step) in steps.iter().enumerate() {
            if let Some(owner) = self.destroyed_type(&holder) {
                return Some(UndividedValue {
                    owner,
                    depth,
                    labels_inside: Vec::new(),
                });
            }
            holder = part_at(&holder, step)?;
        }
        None
    }

    fn destroyed_type(&self, holder: &Type) -> Option<BindingId> {
        match holder {
            Type::Named(owner, _) => self.destroyed.get(owner).copied(),
            _ => None,
        }
    }
}
