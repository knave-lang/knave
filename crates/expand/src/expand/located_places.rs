use rustc_hash::FxHashSet;

use crate::source::Span;

#[derive(Default)]
pub(super) struct LocatedPlaces {
    places: FxHashSet<Span>,
}

impl LocatedPlaces {
    pub fn record(&mut self, place: Span) {
        self.places.insert(place);
    }

    pub fn absorb(&mut self, inner: LocatedPlaces) {
        self.places.extend(inner.places);
    }

    pub fn holds(&self, span: Span) -> bool {
        self.places.contains(&span)
    }
}

#[cfg(test)]
mod tests {
    use super::LocatedPlaces;
    use crate::source::{SourceId, Span};

    struct PlacesFixture;

    impl PlacesFixture {
        fn span(start: usize, end: usize) -> Span {
            Span::new(SourceId::new(0), start..end)
        }
    }

    #[test]
    fn an_inner_frame_joins_the_frame_that_absorbs_it() {
        let mut inner = LocatedPlaces::default();
        inner.record(PlacesFixture::span(3, 5));
        let mut outer = LocatedPlaces::default();
        outer.absorb(inner);
        assert!(outer.holds(PlacesFixture::span(3, 5)));
    }
}
