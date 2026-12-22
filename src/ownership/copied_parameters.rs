use rustc_hash::FxHashMap;

use super::functions::ParamMode;
use crate::core::BindingId;
use crate::types::PlacedCopies;

#[derive(Default)]
pub struct CopiedParameters {
    readers: FxHashMap<BindingId, BindingId>,
    copies: FxHashMap<BindingId, Vec<BindingId>>,
    copied_functions: FxHashMap<BindingId, Vec<BindingId>>,
}

impl CopiedParameters {
    pub fn of(copies: &PlacedCopies) -> Self {
        let mut copied = Self::default();
        for (copy, placed) in copies.iter() {
            let functions = copied.copied_functions.entry(placed.reader).or_default();
            functions.push(copy);
            for [reader, known] in &placed.shared_parameters {
                copied.readers.insert(*known, *reader);
                copied.copies.entry(*reader).or_default().push(*known);
            }
        }
        copied
    }

    pub fn share_reader_modes(&self, modes: &mut FxHashMap<BindingId, ParamMode>) {
        for (copy, reader) in &self.readers {
            if let Some(mode) = modes.get(reader).copied() {
                modes.insert(*copy, mode);
            }
        }
    }

    pub fn reader_of(&self, parameter: BindingId) -> Option<BindingId> {
        self.readers.get(&parameter).copied()
    }

    pub fn copies_of(&self, parameter: BindingId) -> &[BindingId] {
        self.copies.get(&parameter).map_or(&[], Vec::as_slice)
    }

    pub fn copies_of_function(&self, reader: BindingId) -> &[BindingId] {
        (self.copied_functions.get(&reader)).map_or(&[], Vec::as_slice)
    }
}
