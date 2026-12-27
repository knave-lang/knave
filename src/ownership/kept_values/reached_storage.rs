use super::storage_place::StoragePlace;

#[derive(Debug)]
pub(super) struct ReachedStorage {
    storage: StoragePlace,
    places: Vec<StoragePlace>,
}

impl ReachedStorage {
    pub(super) fn new(
        storage: StoragePlace,
        places: impl IntoIterator<Item = StoragePlace>,
    ) -> Self {
        Self {
            storage,
            places: places.into_iter().collect(),
        }
    }

    pub(super) fn join(&mut self, other: Self) {
        self.places.extend(other.places);
    }

    pub(super) fn is_one_of(&self, storages: &[StoragePlace]) -> bool {
        storages.contains(&self.storage)
    }

    pub(super) fn reached_through(&self, place: StoragePlace) -> Option<StoragePlace> {
        self.places.contains(&place).then_some(self.storage)
    }
}
