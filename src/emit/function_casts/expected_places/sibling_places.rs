use super::{Expectation, ExpectedPlaces};
use crate::emit::shared_functions::{Application, ApplicationForm, HeldFunctions, PartPlaces};
use crate::types::Type;

pub(in crate::emit::function_casts) struct SiblingPlaces<'s, 'e> {
    expected: ExpectedPlaces,
    application: Option<&'s Application<'e>>,
}

impl<'s, 'e> SiblingPlaces<'s, 'e> {
    pub(in crate::emit::function_casts) fn of_branches(
        expected: &ExpectedPlaces,
        held: Option<&HeldFunctions>,
    ) -> Self {
        let mut clashing = held
            .map(|held| held.places().clashing())
            .unwrap_or_default();
        clashing.retain(|place| !place.is_empty());
        let mut places = Self {
            expected: expected.clone(),
            application: None,
        };
        places.cast_at(clashing);
        places
    }

    pub(in crate::emit::function_casts) fn of_parts(
        application: &'s Application<'e>,
        built: &Type,
        expected: &ExpectedPlaces,
    ) -> Self {
        let result = application.result_places(built);
        Self {
            expected: expected.moved(|place| result.among_generics(place)),
            application: Some(application),
        }
    }

    pub(in crate::emit::function_casts) fn of_typing_parts(
        application: &'s Application<'e>,
        built: &Type,
        expected: &ExpectedPlaces,
    ) -> Self {
        let expected = match application.form() {
            ApplicationForm::WrittenTemplate => ExpectedPlaces::unknown(),
            _ => expected.typed_from_within(),
        };
        Self::of_parts(application, built, &expected)
    }

    pub(in crate::emit::function_casts) fn cast_clashes_of(&mut self, held: &HeldFunctions) {
        let mut clashing = held.places().clashing();
        clashing
            .retain(|place| self.repeats_cast_at(place) || held.places().begin_as_item_at(place));
        self.cast_at(clashing);
    }

    fn cast_at(&mut self, clashing: Vec<Vec<usize>>) {
        for place in clashing {
            if self.expected.covering(&place).is_none() {
                self.expected.expect(&place, Expectation::Cast);
            }
        }
    }

    fn repeats_cast_at(&self, place: &[usize]) -> bool {
        let repeats = |application: &Application| application.repeats_cast_at(place);
        self.expected.is_opaque && self.application.is_some_and(repeats)
    }

    pub(in crate::emit::function_casts) fn expected_by(
        &self,
        held: Option<&HeldFunctions>,
    ) -> ExpectedPlaces {
        let takes_cast =
            |place: &[usize]| held.is_some_and(|held| held.places().begin_as_item_at(place));
        let mut expected = self.expected.clone();
        expected.places.retain(|expected| {
            expected.expectation != Expectation::Cast || takes_cast(&expected.place)
        });
        expected
    }

    pub(in crate::emit::function_casts) fn fix_branch(&mut self, held: Option<&HeldFunctions>) {
        if self.expected.is_opaque {
            match held {
                Some(held) => self.fix_held(held),
                None => self.expected.settle_at(&[]),
            }
        }
    }

    pub(in crate::emit::function_casts) fn fix_part(
        &mut self,
        part: &PartPlaces,
        held: Option<&HeldFunctions>,
    ) {
        match held {
            Some(held) => self.fix_held(held),
            None => self.fix_unknown(part),
        }
    }

    fn fix_held(&mut self, held: &HeldFunctions) {
        for place in held.places().all() {
            let expectation = match self.expected.covering(place) {
                Some(Expectation::Cast) if self.repeats_cast_at(place) => continue,
                Some(Expectation::Cast) => Expectation::Pointer,
                Some(_) => continue,
                None if held.places().begin_as_pointer_at(place) => Expectation::Pointer,
                None => Expectation::Fixed,
            };
            self.expected.expect(place, expectation);
        }
    }

    fn fix_unknown(&mut self, part: &PartPlaces) {
        for generic in part.open_generics() {
            self.expected.settle_at(&generic);
        }
    }
}
