use rustc_hash::FxHashMap;

use super::literal_place::LiteralPlace;

#[derive(Default)]
pub struct RefusedTypes {
    counts: FxHashMap<LiteralPlace, usize>,
}

impl RefusedTypes {
    pub fn is_empty(&self) -> bool {
        self.counts.is_empty()
    }

    pub(super) fn count_at(&self, place: LiteralPlace) -> usize {
        self.counts.get(&place).copied().unwrap_or_default()
    }
}

impl FromIterator<(LiteralPlace, usize)> for RefusedTypes {
    fn from_iter<Counts: IntoIterator<Item = (LiteralPlace, usize)>>(counts: Counts) -> Self {
        Self {
            counts: (counts.into_iter())
                .filter(|(_, count)| *count > 0)
                .collect(),
        }
    }
}
