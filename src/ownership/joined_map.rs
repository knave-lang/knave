use std::collections::hash_map::Entry;

use rustc_hash::FxHashMap;

use crate::core::BindingId;

pub(super) trait JoinedMap<T> {
    fn combine_with(&mut self, other: Self, combine: fn(T, T) -> T);
}

impl<T: Copy> JoinedMap<T> for FxHashMap<BindingId, T> {
    fn combine_with(&mut self, other: Self, combine: fn(T, T) -> T) {
        for (parameter, value) in other {
            match self.entry(parameter) {
                Entry::Occupied(mut entry) => {
                    let current = entry.get_mut();
                    *current = combine(*current, value);
                }
                Entry::Vacant(entry) => {
                    entry.insert(value);
                }
            }
        }
    }
}
