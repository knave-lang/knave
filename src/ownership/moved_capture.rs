use std::rc::Rc;

use super::moved_place::MovedPlace;
use super::moved_values::{FieldPath, MoveSite};
use super::moving_read::MovingRead;
use crate::core::BindingArena;
use crate::types::{FieldPlace, TypedExpr};

pub struct MovedCapture<'l> {
    pub place: Rc<FieldPlace<'l>>,
    pub read: &'l TypedExpr,
    pub path: FieldPath,
}

impl MovedCapture<'_> {
    pub fn site(&self, bindings: &BindingArena) -> MoveSite {
        MoveSite::Captured {
            read: MovingRead::of(self.read),
            place: MovedPlace::of(&self.place, bindings).owned(),
        }
    }
}
