use super::ExpectedPlaces;
use crate::emit::shared_functions::{
    Application, ApplicationForm, ApplicationPart, HeldFunctions, PartPlaces,
};
use crate::types::Type;

pub(in crate::emit::function_casts) struct ArgumentPlaces<'s, 'e> {
    application: &'s Application<'e>,
    passed: ExpectedPlaces,
    learned: ExpectedPlaces,
}

impl<'s, 'e> ArgumentPlaces<'s, 'e> {
    pub(in crate::emit::function_casts) fn of(
        application: &'s Application<'e>,
        built: &Type,
        expected: &ExpectedPlaces,
    ) -> Self {
        let result = application.result_places(built);
        let among_generics = |place: &[usize]| result.among_generics(place);
        let mut places = Self {
            application,
            passed: expected.moved(among_generics),
            learned: expected.before_a_binding().moved(among_generics),
        };
        places.pass_only_repeated_casts();
        places
    }

    fn pass_only_repeated_casts(&mut self) {
        let mut passed = self.passed.clone();
        passed.retain_casts(|place| self.repeats_cast_at(place));
        self.passed = passed;
    }

    fn repeats_cast_at(&self, place: &[usize]) -> bool {
        let argument = &place[..1];
        self.application.form() == ApplicationForm::Call
            && self.passed.undecided.reach_within(argument, place)
    }

    pub(in crate::emit::function_casts) fn cast_clashes_of(&mut self, held: &HeldFunctions) {
        for place in held.places().clashing() {
            if self.repeats_cast_at(&place) {
                self.passed.cast_at(&place);
            }
            if held.places().begin_as_item_at(&place) {
                self.learned.cast_at(&place);
            }
        }
    }

    pub(in crate::emit::function_casts) fn expected_by(
        &self,
        (position, part): (usize, &ApplicationPart<'_>),
        held: Option<&HeldFunctions>,
    ) -> ExpectedPlaces {
        let expected = if self.application.passes_result_type_to(position) {
            self.passed.over(&self.learned)
        } else {
            self.learned.clone()
        };
        let part_places = self.application.part_places(part);
        (expected.cast_only_first_items_of(held)).within_part(&part_places)
    }

    pub(in crate::emit::function_casts) fn learn_from(
        &mut self,
        (position, part): (usize, &ApplicationPart<'_>),
        held: Option<&HeldFunctions>,
    ) {
        let part_places = self.application.part_places(part);
        if self.application.passes_result_type_to(position) {
            self.learn_passed(&part_places);
        }
        match held {
            Some(held) => self.learn_held(held),
            None => self.settle(&part_places),
        }
    }

    fn learn_passed(&mut self, part: &PartPlaces) {
        for generic in part.open_generics() {
            self.learned.take_pointers_at(&generic, &self.passed);
        }
    }

    fn learn_held(&mut self, held: &HeldFunctions) {
        for place in held.places().all() {
            self.learned.fix_at(place, held);
        }
        (self.learned.undecided).extend(held.places().undecided().clone());
    }

    fn settle(&mut self, part: &PartPlaces) {
        for generic in part.open_generics() {
            self.passed.settle_at(&generic);
            self.learned.settle_at(&generic);
        }
    }
}
