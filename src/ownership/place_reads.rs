use super::lent_text::LentText;
use super::lent_text_origin::LentTextOrigin;
use super::place_read::PlaceRead;
use crate::core::BindingArena;
use crate::types::TypedExpr;

pub struct PlaceReads<'n> {
    bindings: &'n BindingArena,
}

impl<'n> PlaceReads<'n> {
    pub fn new(bindings: &'n BindingArena) -> Self {
        Self { bindings }
    }

    pub fn of(&self, value: &TypedExpr) -> Option<PlaceRead<'n>> {
        let place = value.field_place()?;
        Some(PlaceRead {
            written: place.written(self.bindings),
            field_owner: (place.reads_field()).then(|| self.bindings.get(place.root).name()),
        })
    }

    pub fn lent_text(&self, value: &TypedExpr) -> LentText<'n> {
        LentText {
            span: value.span,
            origin: LentTextOrigin::User(self.of(value)),
            owner: None,
        }
    }
}
