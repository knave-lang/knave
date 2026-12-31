pub(super) struct SharedPlaces {
    places: Vec<Vec<usize>>,
}

impl SharedPlaces {
    pub(super) fn new(places: Vec<Vec<usize>>) -> Self {
        Self { places }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub(super) fn holds_the_whole(&self) -> bool {
        self.places.iter().any(Vec::is_empty)
    }

    pub(super) fn within(&self, part: usize) -> Self {
        let inner = (self.places.iter())
            .filter_map(|place| place.strip_prefix(&[part]).map(<[usize]>::to_vec));
        Self::new(inner.collect())
    }
}
