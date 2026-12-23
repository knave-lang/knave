use rustc_hash::FxHashMap;

use crate::types::parameter_place::ParameterPlace;

#[derive(Default)]
pub struct RefusedSignatures {
    counts: FxHashMap<ParameterPlace, usize>,
}

impl RefusedSignatures {
    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    pub(in crate::types) fn count_at(&self, place: ParameterPlace) -> usize {
        self.counts.get(&place).copied().unwrap_or_default()
    }
}

impl FromIterator<(ParameterPlace, usize)> for RefusedSignatures {
    fn from_iter<Counts: IntoIterator<Item = (ParameterPlace, usize)>>(counts: Counts) -> Self {
        Self {
            counts: (counts.into_iter())
                .filter(|(_, count)| *count > 0)
                .collect(),
        }
    }
}
