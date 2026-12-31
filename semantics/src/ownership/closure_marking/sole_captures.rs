use rustc_hash::FxHashSet;

use super::captured_place::CapturedPlace;
use super::met_types::MetTypes;
use super::owned_copies::OwnedCopies;
use super::written_body::WrittenBody;
use crate::core::BindingId;
use crate::ownership::captured_reads::CapturedReads;
use crate::types::{TypeDeclarations, TypedLambda};

pub struct SoleCaptures<'l> {
    closure: &'l TypedLambda,
    places: Vec<CapturedPlace<'l>>,
}

impl<'l> SoleCaptures<'l> {
    pub fn of(
        closure: &'l TypedLambda,
        function: &WrittenBody,
        types: &TypeDeclarations,
    ) -> Option<Self> {
        let places: Vec<_> = (CapturedReads::of(closure).iter())
            .map(|captured| CapturedPlace::of(captured, function, types))
            .collect();
        let inside = WrittenBody::of(closure);
        let is_only_use = places.iter().map(CapturedPlace::local).all(|local| {
            function.binds_beside(local, closure)
                && function.mentions(local) == inside.mentions(local)
        });
        (is_only_use && !places.is_empty()).then_some(Self { closure, places })
    }

    pub fn locals(&self) -> Vec<BindingId> {
        self.places.iter().map(CapturedPlace::local).collect()
    }

    pub fn move_as_they_are_borrowed(&self) -> bool {
        (self.places.iter()).all(CapturedPlace::is_known_to_move_as_it_is_borrowed)
    }

    pub fn move_as_copies(&self, copies: &OwnedCopies) -> bool {
        self.places
            .iter()
            .all(|place| place.moves_as_a_copy(copies))
    }

    pub fn reach_a_destructor(&self, destroyed: &FxHashSet<BindingId>) -> bool {
        (self.places.iter()).any(|place| place.is_in_a_value_with_a_destructor(destroyed))
    }

    pub fn met_types(&self) -> MetTypes<'l> {
        let captured = self.places.iter().map(CapturedPlace::root_type);
        MetTypes::new(self.closure, captured.collect())
    }
}
