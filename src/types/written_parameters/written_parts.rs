use super::written_extent::WrittenExtent;
use crate::types::ty::Type;

pub(in crate::types) struct WrittenParts {
    declared: Option<Vec<WrittenExtent>>,
}

impl WrittenParts {
    pub(in crate::types) fn all_whole() -> Self {
        Self { declared: None }
    }

    pub(in crate::types) fn of_declared(declared: &[&Type]) -> Self {
        let extents = declared.iter().copied().map(WrittenExtent::of_declared);
        Self {
            declared: Some(extents.collect()),
        }
    }

    pub(in crate::types) fn at(&self, position: usize) -> WrittenExtent {
        match &self.declared {
            Some(extents) => extents[position],
            None => WrittenExtent::Whole,
        }
    }
}
