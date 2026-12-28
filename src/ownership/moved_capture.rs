use std::rc::Rc;

use super::captured_part::CapturedPart;
use super::moved_place::MovedPlace;
use super::moved_values::{FieldPath, MoveSite};
use super::moving_read::MovingRead;
use super::taken_whole::TakenWhole;
use super::undivided_value::UndividedValue;
use crate::core::{BindingArena, BindingId};
use crate::types::{FieldPlace, NameDisplay, TypedExpr};

pub struct MovedCapture<'l> {
    place: Rc<FieldPlace<'l>>,
    read: &'l TypedExpr,
    part: CapturedPart,
}

impl<'l> MovedCapture<'l> {
    pub fn new(place: Rc<FieldPlace<'l>>, read: &'l TypedExpr, part: CapturedPart) -> Self {
        Self { place, read, part }
    }

    pub fn root(&self) -> BindingId {
        self.place.root
    }

    pub fn into_path(self) -> FieldPath {
        self.part.path
    }

    pub fn site(&self, bindings: &BindingArena) -> MoveSite {
        MoveSite::Captured {
            read: MovingRead::of(self.read),
            place: MovedPlace::of(&self.place, bindings).owned(),
            whole: (self.part.undivided.as_ref()).map(|value| self.taken_whole(value, bindings)),
            is_decided: self.part.is_decided,
        }
    }

    fn taken_whole(&self, value: &UndividedValue, bindings: &BindingArena) -> TakenWhole {
        let around: Vec<_> = (self.place.path.iter().copied())
            .take(value.depth)
            .chain(&value.labels_inside)
            .collect();
        let taken = FieldPlace {
            path: around,
            ..*self.place
        };
        TakenWhole {
            place: MovedPlace::of(&taken, bindings).owned(),
            type_name: NameDisplay::new(bindings).show(value.owner).into(),
        }
    }
}
