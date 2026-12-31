use crate::core::BindingArena;
use crate::types::TypedExpr;

pub struct PlaceRead<'n> {
    pub written: String,
    pub field_owner: Option<&'n str>,
}

impl<'n> PlaceRead<'n> {
    pub fn of(value: &TypedExpr, bindings: &'n BindingArena) -> Option<Self> {
        let place = value.field_place()?;
        Some(Self {
            written: place.written(bindings),
            field_owner: (place.reads_field()).then(|| bindings.get(place.root).name()),
        })
    }
}
