use super::literal_place::LiteralPlace;
use super::suggested_scheme::SuggestedScheme;

#[derive(Clone)]
pub struct TypeTrials {
    place: LiteralPlace,
    in_order: Vec<SuggestedScheme>,
}

impl TypeTrials {
    pub(in crate::types) fn new(place: LiteralPlace, in_order: Vec<SuggestedScheme>) -> Self {
        Self { place, in_order }
    }

    pub fn place(&self) -> LiteralPlace {
        self.place
    }

    pub fn count_refused(&self, refuses: impl Fn(&SuggestedScheme) -> bool) -> usize {
        (self.in_order.iter())
            .take_while(|signature| refuses(signature))
            .count()
    }
}
