use super::ExpectedPlaces;
use crate::emit::shared_functions::{
    Construction, ConstructionForm, ConstructionPart, FunctionPlaces, HeldFunctions,
};
use crate::types::Type;

pub(in crate::emit::function_casts) struct ArgumentPlaces<'s, 'e> {
    construction: &'s Construction<'e>,
    expected: ExpectedPlaces,
    undecided_outside: FunctionPlaces,
}

impl<'s, 'e> ArgumentPlaces<'s, 'e> {
    pub(in crate::emit::function_casts) fn of(
        construction: &'s Construction<'e>,
        built: &Type,
        expected: &ExpectedPlaces,
    ) -> Self {
        let result = construction.result_places(built);
        let expected = match construction.form() {
            ConstructionForm::Inserts => expected.before_inserts(),
            _ => expected.clone(),
        };
        let expected = expected.moved(|place| result.among_generics(place));
        Self {
            construction,
            undecided_outside: expected.undecided.clone(),
            expected,
        }
    }

    pub(in crate::emit::function_casts) fn cast_clashes_of(&mut self, held: &HeldFunctions) {
        for place in held.places().clashing() {
            if self.repeats_cast_at(&place) || held.places().begin_as_item_at(&place) {
                self.expected.cast_at(&place);
            }
        }
    }

    fn repeats_cast_at(&self, place: &[usize]) -> bool {
        let argument = &place[..1];
        self.construction.form() == ConstructionForm::Arguments
            && self.undecided_outside.reach_within(argument, place)
    }

    pub(in crate::emit::function_casts) fn expected_by(
        &self,
        part: &ConstructionPart<'_>,
        held: Option<&HeldFunctions>,
    ) -> ExpectedPlaces {
        let part_places = self.construction.part_places(part);
        let expected = self.expected.clone().cast_only_first_items_of(held);
        let within_part = (expected.moved(|place| part_places.within_part(place)))
            .pointing_at(part_places.known());
        match self.construction.form() {
            ConstructionForm::Array | ConstructionForm::Inserts => within_part,
            _ => within_part.undecided_at(part_places.open()),
        }
    }

    pub(in crate::emit::function_casts) fn learn_from(
        &mut self,
        part: &ConstructionPart<'_>,
        held: Option<&HeldFunctions>,
    ) {
        match held {
            Some(held) => self.learn_held(held),
            None => self.settle(part),
        }
    }

    fn learn_held(&mut self, held: &HeldFunctions) {
        for place in held.places().all() {
            if !self.repeats_cast_at(place) {
                self.expected.fix_at(place, held);
            }
        }
        (self.expected.undecided).extend(held.places().undecided().clone());
    }

    fn settle(&mut self, part: &ConstructionPart<'_>) {
        for generic in self.construction.part_places(part).open_generics() {
            self.expected.settle_at(&generic);
        }
    }
}
