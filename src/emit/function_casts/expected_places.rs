mod argument_places;
mod branch_places;

pub(super) use argument_places::ArgumentPlaces;
pub(super) use branch_places::BranchPlaces;

use super::expectation::Expectation;
use crate::emit::shared_functions::{FunctionPlaces, HeldFunctions, PartPlaces};
use crate::types::Type;

#[derive(Clone, Default)]
pub(super) struct ExpectedPlaces {
    places: Vec<ExpectedPlace>,
    undecided: FunctionPlaces,
}

#[derive(Clone)]
struct ExpectedPlace {
    place: Vec<usize>,
    expectation: Expectation,
}

impl From<&Type> for ExpectedPlaces {
    fn from(written: &Type) -> Self {
        let mut places = Self::unknown();
        places.expect_written(written, &[]);
        places
    }
}

impl From<Expectation> for ExpectedPlaces {
    fn from(whole: Expectation) -> Self {
        let mut places = Self::unknown();
        places.expect(&[], whole);
        places
    }
}

impl ExpectedPlaces {
    pub(super) fn unknown() -> Self {
        Self::default()
    }

    pub(super) fn of_opaque_result(definition: &Type) -> Self {
        let mut places = Self::unknown();
        if let Type::Function(_, parameters, result) = definition {
            places.undecided = FunctionPlaces::of(result).within(parameters.len());
        }
        places
    }

    fn expect_written(&mut self, ty: &Type, place: &[usize]) {
        if matches!(ty, Type::Function(..)) {
            self.expect(place, Expectation::Pointer);
            return;
        }
        for (position, part) in ty.parts().into_iter().enumerate() {
            self.expect_written(part, &[place, &[position]].concat());
        }
    }

    fn expect(&mut self, place: &[usize], expectation: Expectation) {
        self.places.retain(|expected| expected.place != place);
        self.places.push(ExpectedPlace {
            place: place.to_vec(),
            expectation,
        });
    }

    fn cast_at(&mut self, place: &[usize]) {
        if self.covering(place).is_none() {
            self.expect(place, Expectation::Cast);
        }
    }

    pub(super) fn cast_only_first_items_of(mut self, held: Option<&HeldFunctions>) -> Self {
        self.retain_casts(|place| held.is_some_and(|held| held.places().begin_as_item_at(place)));
        self
    }

    fn retain_casts(&mut self, takes_cast: impl Fn(&[usize]) -> bool) {
        self.places.retain(|expected| {
            expected.expectation != Expectation::Cast || takes_cast(&expected.place)
        });
    }

    fn fix_at(&mut self, place: &[usize], held: &HeldFunctions) {
        let expectation = match self.covering(place) {
            Some(Expectation::Cast) => Expectation::Pointer,
            Some(_) => return,
            None if held.places().begin_as_pointer_at(place) => Expectation::Pointer,
            None => Expectation::Fixed,
        };
        self.expect(place, expectation);
    }

    fn settle_at(&mut self, place: &[usize]) {
        for expected in &mut self.places {
            if expected.expectation == Expectation::Cast {
                expected.expectation = Expectation::Pointer;
            }
        }
        self.expect(place, Expectation::Fixed);
    }

    pub(super) fn casts_the_whole(&self) -> bool {
        self.covering(&[]) == Some(Expectation::Cast)
    }

    fn covering(&self, place: &[usize]) -> Option<Expectation> {
        let covers = |expected: &&ExpectedPlace| place.starts_with(&expected.place);
        let covering = self.places.iter().find(covers);
        covering.map(|expected| expected.expectation)
    }

    pub(super) fn within(&self, part: usize) -> Self {
        self.moved(|place| match place.strip_prefix(&[part]) {
            Some(inner) => vec![inner.to_vec()],
            None if place.is_empty() => vec![Vec::new()],
            None => Vec::new(),
        })
    }

    pub(super) fn within_part(&self, part: &PartPlaces) -> Self {
        let mut written = self.clone();
        for expected in &mut written.places {
            if part.are_written_by_a_parameter(&expected.place) {
                expected.expectation = Expectation::Pointer;
            }
        }
        let mut within_part = written.moved(|place| part.within_part(place));
        for known in part.known() {
            within_part.expect(known, Expectation::Pointer);
        }
        within_part
    }

    pub(super) fn before_a_binding(&self) -> Self {
        let typed_from_within =
            (self.places.iter()).filter(|expected| match expected.expectation {
                Expectation::Cast => true,
                Expectation::Pointer => !expected.place.is_empty(),
                Expectation::Fixed => false,
            });
        let places = typed_from_within.map(|expected| ExpectedPlace {
            place: expected.place.clone(),
            expectation: Expectation::Cast,
        });
        Self {
            places: places.collect(),
            undecided: FunctionPlaces::default(),
        }
    }

    fn over(&self, learned: &Self) -> Self {
        let mut joined = self.clone();
        let uncovered =
            (learned.places.iter()).filter(|expected| self.covering(&expected.place).is_none());
        joined.places.extend(uncovered.cloned());
        joined.undecided.extend(learned.undecided.clone());
        joined
    }

    fn take_pointers_at(&mut self, generic: &[usize], passed: &Self) {
        for expected in &passed.places {
            let is_pointer = expected.expectation == Expectation::Pointer;
            if is_pointer && expected.place.starts_with(generic) {
                self.expect(&expected.place, Expectation::Pointer);
            }
        }
        let under_generic = |place: &[usize]| place.starts_with(generic).then(|| place.to_vec());
        let undecided = (passed.undecided).moved(|place| Vec::from_iter(under_generic(place)));
        self.undecided.extend(undecided);
    }

    fn moved(&self, moved_places: impl Fn(&[usize]) -> Vec<Vec<usize>>) -> Self {
        let places = self.places.iter().flat_map(|expected| {
            let moved = moved_places(&expected.place).into_iter();
            moved.map(|place| ExpectedPlace {
                place,
                expectation: expected.expectation,
            })
        });
        Self {
            places: places.collect(),
            undecided: self.undecided.moved(moved_places),
        }
    }
}
