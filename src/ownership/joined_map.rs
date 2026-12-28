use std::collections::hash_map::Entry;
use std::mem;

use rustc_hash::FxHashMap;

use crate::core::BindingId;

pub(super) trait JoinedMap<T> {
    fn combine_with(&mut self, other: Self, commutative: fn(T, T) -> T);
}

impl<T: Copy> JoinedMap<T> for FxHashMap<BindingId, T> {
    fn combine_with(&mut self, mut other: Self, commutative: fn(T, T) -> T) {
        if self.len() < other.len() {
            mem::swap(self, &mut other);
        }
        for (parameter, value) in other {
            match self.entry(parameter) {
                Entry::Occupied(mut entry) => {
                    let current = entry.get_mut();
                    *current = commutative(*current, value);
                }
                Entry::Vacant(entry) => {
                    entry.insert(value);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MapFixture;

    impl MapFixture {
        const SHARED: BindingId = BindingId::from_index(1);
        const OTHER: BindingId = BindingId::from_index(2);

        fn few() -> FxHashMap<BindingId, usize> {
            FxHashMap::from_iter([(Self::SHARED, 1)])
        }

        fn many() -> FxHashMap<BindingId, usize> {
            FxHashMap::from_iter([(Self::SHARED, 2), (Self::OTHER, 3)])
        }

        fn sum() -> FxHashMap<BindingId, usize> {
            FxHashMap::from_iter([(Self::SHARED, 3), (Self::OTHER, 3)])
        }
    }

    #[test]
    fn a_smaller_map_takes_the_entries_of_a_larger_one() {
        let mut joined = MapFixture::few();
        joined.combine_with(MapFixture::many(), usize::saturating_add);
        assert_eq!(joined, MapFixture::sum());
    }

    #[test]
    fn a_larger_map_takes_the_entries_of_a_smaller_one() {
        let mut joined = MapFixture::many();
        joined.combine_with(MapFixture::few(), usize::saturating_add);
        assert_eq!(joined, MapFixture::sum());
    }
}
