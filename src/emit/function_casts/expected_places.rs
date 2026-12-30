mod sibling_places;

pub(super) use sibling_places::SiblingPlaces;

use super::expectation::Expectation;
use crate::emit::shared_functions::PartPlaces;
use crate::types::Type;

#[derive(Clone, Default)]
pub(super) struct ExpectedPlaces {
    places: Vec<ExpectedPlace>,
    is_opaque: bool,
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

    pub(super) fn opaque() -> Self {
        Self {
            is_opaque: true,
            ..Self::default()
        }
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
        self.typed_from_within().without_opaque_type()
    }

    fn typed_from_within(&self) -> Self {
        let mut expected = self.clone();
        expected
            .places
            .retain(|expected| match expected.expectation {
                Expectation::Cast => true,
                Expectation::Pointer => !expected.place.is_empty(),
                Expectation::Fixed => false,
            });
        for expected in &mut expected.places {
            expected.expectation = Expectation::Cast;
        }
        expected
    }

    pub(super) fn without_opaque_type(self) -> Self {
        Self {
            is_opaque: false,
            ..self
        }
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
            is_opaque: self.is_opaque,
        }
    }
}
