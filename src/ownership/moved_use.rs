use super::moved_value_problems::MoveSpans;
use super::moved_values::{MoveSite, MovedValues};
use crate::source::Span;
use crate::types::FieldPlace;

pub struct MovedUse<'u> {
    pub place: &'u FieldPlace<'u>,
    pub span: Span,
    pub site: &'u MoveSite,
}

impl MovedUse<'_> {
    pub fn spans(&self) -> MoveSpans {
        let (used, moved) = (self.span, self.site.span());
        MoveSpans { used, moved }
    }

    pub fn moved_by(&self, pass: &MovedValues) -> bool {
        pass.site_overlapping(self.place.root, self.place.names())
            .is_some_and(|moved| moved.span() == self.site.span())
    }
}
