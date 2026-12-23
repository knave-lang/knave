use std::rc::Rc;

use super::moved_place::MovedPlace;
use super::moved_values::{FieldPath, MoveSite};
use super::moving_read::MovingRead;
use crate::core::{BindingArena, BindingId};
use crate::types::{FieldPlace, TypedExpr};

pub struct MovedCapture<'l> {
    place: Rc<FieldPlace<'l>>,
    read: &'l TypedExpr,
    path: FieldPath,
}

impl<'l> MovedCapture<'l> {
    pub fn new(place: Rc<FieldPlace<'l>>, read: &'l TypedExpr, path: FieldPath) -> Self {
        Self { place, read, path }
    }

    pub fn root(&self) -> BindingId {
        self.place.root
    }

    pub fn into_path(self) -> FieldPath {
        self.path
    }

    pub fn site(&self, bindings: &BindingArena) -> MoveSite {
        MoveSite::Captured {
            read: MovingRead::of(self.read),
            place: MovedPlace::of(&self.place, bindings).owned(),
        }
    }
}
