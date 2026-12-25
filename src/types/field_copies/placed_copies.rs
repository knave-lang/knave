use rustc_hash::FxHashMap;

use crate::core::BindingId;

#[derive(Default)]
pub struct PlacedCopies {
    by_binding: FxHashMap<BindingId, PlacedCopy>,
}

pub struct PlacedCopy {
    reader: BindingId,
    rust_name: String,
    shared_parameters: Vec<[BindingId; 2]>,
}

impl PlacedCopy {
    pub(super) fn new(
        reader: BindingId,
        rust_name: String,
        shared_parameters: Vec<[BindingId; 2]>,
    ) -> Self {
        Self {
            reader,
            rust_name,
            shared_parameters,
        }
    }

    pub fn reader(&self) -> BindingId {
        self.reader
    }

    pub fn shared_parameters(&self) -> &[[BindingId; 2]] {
        &self.shared_parameters
    }

    pub fn shares(&self, parameter: BindingId) -> bool {
        (self.shared_parameters.iter()).any(|[_, known]| *known == parameter)
    }
}

impl PlacedCopies {
    pub(super) fn new(by_binding: FxHashMap<BindingId, PlacedCopy>) -> Self {
        Self { by_binding }
    }

    pub fn reader_or_itself(&self, definition: BindingId) -> BindingId {
        (self.by_binding.get(&definition)).map_or(definition, |placed| placed.reader)
    }

    pub fn rust_name(&self, copy: BindingId) -> Option<&str> {
        (self.by_binding.get(&copy)).map(|placed| placed.rust_name.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (BindingId, &PlacedCopy)> {
        self.by_binding.iter().map(|(copy, placed)| (*copy, placed))
    }
}
