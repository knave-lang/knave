use super::ExpectedPlaces;
use crate::emit::shared_functions::HeldFunctions;

pub(in crate::emit::function_casts) struct BranchPlaces {
    expected: ExpectedPlaces,
}

impl BranchPlaces {
    pub(in crate::emit::function_casts) fn of(
        expected: &ExpectedPlaces,
        held: Option<&HeldFunctions>,
    ) -> Self {
        let mut clashing = held
            .map(|held| held.places().clashing())
            .unwrap_or_default();
        clashing.retain(|place| !place.is_empty());
        let mut expected = expected.clone();
        for place in clashing {
            expected.cast_at(&place);
        }
        Self { expected }
    }

    pub(in crate::emit::function_casts) fn expected_by(
        &self,
        held: Option<&HeldFunctions>,
    ) -> ExpectedPlaces {
        self.expected.clone().cast_only_first_items_of(held)
    }

    pub(in crate::emit::function_casts) fn fix(&mut self, held: Option<&HeldFunctions>) {
        match held {
            Some(held) => self.fix_held(held),
            None if self.expected.undecided.is_empty() => {}
            None => self.expected.settle_at(&[]),
        }
    }

    fn fix_held(&mut self, held: &HeldFunctions) {
        for place in held.places().all() {
            if place.is_empty() {
                self.expected.retain_casts(|place| !place.is_empty());
            } else if self.expected.undecided.reach_within(&[], place) {
                self.expected.fix_at(place, held);
            }
        }
    }
}
