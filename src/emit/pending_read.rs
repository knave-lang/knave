use super::held_place::HeldPlace;
use crate::types::{Borrow, RustLeaf, Type, TypedArgument, TypedExpr};

pub(super) struct PendingRead {
    position: usize,
    read: TypedArgument,
    part: ReadPart,
}

enum ReadPart {
    Argument,
    Place,
}

impl PendingRead {
    pub(super) fn of_argument(position: usize, read: TypedArgument) -> Self {
        let part = ReadPart::Argument;
        Self {
            position,
            read,
            part,
        }
    }

    pub(super) fn of_place(position: usize, place: TypedExpr) -> Self {
        Self {
            position,
            read: Self::by_value(place),
            part: ReadPart::Place,
        }
    }

    pub(super) fn position(&self) -> usize {
        self.position
    }

    pub(super) fn read(&self) -> &TypedArgument {
        &self.read
    }

    pub(super) fn name(&self) -> String {
        let part = match self.part {
            ReadPart::Argument => "call_argument",
            ReadPart::Place => "call_read",
        };
        format!("{part}_{}", self.position)
    }

    pub(super) fn replace_in(self, argument: &mut TypedArgument, ty: Type, temporary: &str) {
        match self.part {
            ReadPart::Argument => {
                let value = RustLeaf::new(temporary).typed(ty, argument.value.span);
                *argument = Self::by_value(value);
            }
            ReadPart::Place => {
                HeldPlace::new(self.read.value, temporary).replace_in(&mut argument.value);
            }
        }
    }

    fn by_value(value: TypedExpr) -> TypedArgument {
        TypedArgument {
            value,
            borrow: Borrow::None,
        }
    }
}
