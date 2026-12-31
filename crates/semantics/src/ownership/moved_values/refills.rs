use super::{MovedField, MovedValues};
use crate::types::FieldPlace;

#[derive(Clone, Default)]
pub(in crate::ownership) struct Refills<'e> {
    places: Vec<FieldPlace<'e>>,
}

impl<'e> Refills<'e> {
    pub(in crate::ownership) fn at(place: &FieldPlace<'e>) -> Self {
        Self {
            places: vec![place.clone()],
        }
    }

    pub(in crate::ownership) fn end_moves(&self, moved: MovedValues) -> MovedValues {
        self.end_moves_unless_read_before_set(moved, &[])
    }

    pub(super) fn end_moves_unless_read_before_set(
        &self,
        mut moved: MovedValues,
        read_before_set: &[FieldPlace],
    ) -> MovedValues {
        moved.retain(|root, field| {
            let mut refilled = self.places.iter().filter(|place| place.root == root);
            let mut read = read_before_set.iter().filter(|place| place.root == root);
            !refilled.any(|place| MovedField::is_refilled_by(field, place))
                || read.any(|place| MovedField::is_read_by(field, place))
        });
        moved
    }

    pub(super) fn covers(&self, place: &FieldPlace) -> bool {
        self.places.iter().any(|refilled| refilled.holds(place))
    }

    pub(super) fn add_all(&mut self, places: impl IntoIterator<Item = FieldPlace<'e>>) {
        for place in places {
            if !self.covers(&place) {
                self.places.push(place);
            }
        }
    }

    pub(super) fn shared_with(self, other: Self) -> Self {
        let mut shared = Self::default();
        shared.add_all(self.covered_by(&other));
        shared.add_all(other.covered_by(&self));
        shared
    }

    fn covered_by(&self, other: &Self) -> impl Iterator<Item = FieldPlace<'e>> {
        let covered = self.places.iter().filter(|place| other.covers(place));
        covered.cloned()
    }
}
