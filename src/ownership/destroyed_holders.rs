use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::part_types::PartTypes;
use crate::core::BindingId;
use crate::types::{FieldPlace, Type, TypeDeclarations};

pub struct DestroyedHolders<'a> {
    parts: PartTypes<'a>,
    destroyed: &'a FxHashSet<BindingId>,
}

pub struct DestroyedHolder {
    pub owner: BindingId,
    pub depth: usize,
    pub label: Rc<str>,
}

impl<'a> DestroyedHolders<'a> {
    pub fn new(types: &'a TypeDeclarations, destroyed: &'a FxHashSet<BindingId>) -> Self {
        Self {
            parts: PartTypes::new(types),
            destroyed,
        }
    }

    pub fn around_place(&self, place: &FieldPlace) -> Option<Vec<DestroyedHolder>> {
        self.along(place.root_type, &place.path, |holder, label| {
            Some((Rc::clone(&label.name), self.parts.at(holder, label)?))
        })
    }

    pub fn inside_value(&self, whole: &Type, part: &[Rc<str>]) -> Option<Vec<DestroyedHolder>> {
        self.along(whole, part, |holder, name| {
            Some((Rc::clone(name), self.parts.named(holder, name)?))
        })
    }

    fn along<Step>(
        &self,
        whole: &Type,
        steps: &[Step],
        part_at: impl Fn(&Type, &Step) -> Option<(Rc<str>, Type)>,
    ) -> Option<Vec<DestroyedHolder>> {
        let mut holders = Vec::new();
        let mut holder = whole.clone();
        for (depth, step) in steps.iter().enumerate() {
            let (label, part) = part_at(&holder, step)?;
            if let Some(owner) = self.destroyed_type(&holder) {
                holders.push(DestroyedHolder {
                    owner,
                    depth,
                    label,
                });
            }
            holder = part;
        }
        Some(holders)
    }

    fn destroyed_type(&self, holder: &Type) -> Option<BindingId> {
        match holder {
            Type::Named(owner, _) => self.destroyed.get(owner).copied(),
            _ => None,
        }
    }
}
