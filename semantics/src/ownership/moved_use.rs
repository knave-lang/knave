use super::moved_value_problems::MoveSpans;
use super::moved_values::{MoveSite, MovedValues};
use crate::core::BindingArena;
use crate::source::Span;
use crate::types::FieldPlace;

pub struct MovedUse<'u> {
    place: &'u FieldPlace<'u>,
    span: Span,
    site: &'u MoveSite,
}

impl<'u> MovedUse<'u> {
    pub fn new(place: &'u FieldPlace<'u>, span: Span, site: &'u MoveSite) -> Self {
        Self { place, span, site }
    }

    pub fn after(&self, site: &'u MoveSite) -> Self {
        Self::new(self.place, self.span, site)
    }

    pub fn place(&self) -> &'u FieldPlace<'u> {
        self.place
    }

    pub fn site(&self) -> &'u MoveSite {
        self.site
    }

    pub fn moved_place(&self, bindings: &'u BindingArena) -> &'u str {
        self.site.moved_place(bindings.get(self.place.root).name())
    }

    pub fn spans(&self) -> MoveSpans {
        let (used, moved) = (self.span, self.site.span());
        MoveSpans { used, moved }
    }

    pub fn moved_by(&self, pass: &MovedValues) -> bool {
        pass.site_overlapping(self.place.root, self.place.names())
            .is_some_and(|moved| moved.span() == self.site.span())
    }
}
