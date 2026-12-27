mod value_user;

pub use value_user::ValueUser;

use super::moved_value_problems::MoveSpans;
use super::moved_values::{MoveSite, MovedValues};
use crate::core::BindingArena;
use crate::source::Span;
use crate::types::FieldPlace;

#[derive(Clone, Copy)]
pub struct PlaceUse<'u> {
    pub place: &'u FieldPlace<'u>,
    pub span: Span,
    pub user: ValueUser,
}

pub struct MovedUse<'u> {
    used: PlaceUse<'u>,
    site: &'u MoveSite,
}

impl<'u> MovedUse<'u> {
    pub fn new(used: PlaceUse<'u>, site: &'u MoveSite) -> Self {
        Self { used, site }
    }

    pub fn after(&self, site: &'u MoveSite) -> Self {
        Self::new(self.used, site)
    }

    pub fn used(&self) -> PlaceUse<'u> {
        self.used
    }

    pub fn site(&self) -> &'u MoveSite {
        self.site
    }

    pub fn moved_place(&self, bindings: &'u BindingArena) -> &'u str {
        self.site
            .moved_place(bindings.get(self.used.place.root).name())
    }

    pub fn spans(&self) -> MoveSpans {
        let (used, moved) = (self.used.span, self.site.span());
        MoveSpans { used, moved }
    }

    pub fn moved_by(&self, pass: &MovedValues) -> bool {
        pass.site_overlapping(self.used.place.root, self.used.place.names())
            .is_some_and(|moved| moved.span() == self.site.span())
    }
}
