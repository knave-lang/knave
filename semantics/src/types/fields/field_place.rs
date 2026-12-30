use super::written_root::WrittenRoot;
use crate::core::{BindingArena, BindingId, FieldLabel, FieldSpelling};
use crate::types::ty::Type;

#[derive(Clone)]
pub struct FieldPlace<'a> {
    pub root: BindingId,
    pub root_type: &'a Type,
    pub path: Vec<&'a FieldLabel>,
}

impl<'a> FieldPlace<'a> {
    pub fn whole(root: BindingId, root_type: &'a Type) -> Self {
        let path = Vec::new();
        Self {
            root,
            root_type,
            path,
        }
    }

    pub fn reads_field(&self) -> bool {
        !self.path.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> + Clone {
        self.path.iter().map(|label| &*label.name)
    }

    pub fn holds(&self, part: &FieldPlace) -> bool {
        self.root == part.root
            && self.path.len() <= part.path.len()
            && self
                .names()
                .zip(part.names())
                .all(|(own, other)| own == other)
    }

    pub fn pair_part_type(&self) -> Option<&Type> {
        self.path.iter().try_fold(self.root_type, |owner, label| {
            match (label.spelling, owner) {
                (FieldSpelling::Pair(position), Type::Named(_, parts)) => position.part_of(parts),
                _ => None,
            }
        })
    }

    pub fn written(&self, bindings: &BindingArena) -> String {
        WrittenRoot::named(bindings.get(self.root).name()).with_fields(&self.path)
    }

    pub fn written_borrowed(&self, bindings: &BindingArena) -> String {
        WrittenRoot::borrowed(bindings.get(self.root).name()).with_fields(&self.path)
    }
}

impl PartialEq for FieldPlace<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root && self.names().eq(other.names())
    }
}
