use super::added_reference::AddedReference;
use crate::types::{ExtraLayers, Type, TypedArgument};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PartDetail {
    Apart,
    Whole,
}

impl PartDetail {
    pub fn shows_a_borrow_copied_through_a_reference(self) -> bool {
        self == Self::Apart
    }

    pub fn reference_shown(self, added: AddedReference) -> AddedReference {
        match (self, added) {
            (Self::Whole, AddedReference::ToACopy) => AddedReference::None,
            _ => added,
        }
    }

    pub fn layers_taken_off(self, argument: &TypedArgument, parameter: Option<&Type>) -> usize {
        match self {
            Self::Apart => ExtraLayers::of(argument, parameter).count(),
            Self::Whole => {
                (argument.layers_collapsed_onto_a_shared_reference()).unwrap_or_default()
            }
        }
    }
}
