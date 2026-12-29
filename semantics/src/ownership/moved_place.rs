use std::rc::Rc;

use crate::core::BindingArena;
use crate::types::{FieldPlace, Type, WrittenRoot};

#[derive(Clone)]
pub struct MovedPlace {
    written: Rc<str>,
    borrowed: Option<Rc<str>>,
    is_closure: bool,
}

impl MovedPlace {
    pub fn of(place: &FieldPlace, bindings: &BindingArena) -> Self {
        let written = place.written(bindings).into();
        let borrowed = Some(place.written_borrowed(bindings).into());
        let is_closure = matches!(place.pair_part_type(), Some(Type::Function(..)));
        Self {
            written,
            borrowed,
            is_closure,
        }
    }

    pub fn whole(name: &str) -> Self {
        Self {
            written: name.into(),
            borrowed: Some(WrittenRoot::borrowed(name).into_text().into()),
            is_closure: false,
        }
    }

    pub fn owned(self) -> Self {
        Self {
            borrowed: None,
            ..self
        }
    }

    pub fn written(&self) -> &str {
        &self.written
    }

    pub fn borrowed(&self) -> Option<&str> {
        self.borrowed.as_deref()
    }

    pub fn is_closure(&self) -> bool {
        self.is_closure
    }
}
