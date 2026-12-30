use super::captured_place::CapturedPlace;
use super::met_types::MetTypes;
use super::written_body::WrittenBody;
use crate::core::BindingId;
use crate::ownership::captured_reads::CapturedReads;
use crate::types::{CopyRules, TypeDeclarations, TypedLambda};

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
            .map(|captured| CapturedPlace::of(captured, types))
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

    pub fn include_an_unconsumed_owned_place(&self, copy: &CopyRules) -> bool {
        let consumed = self.closure.facts.moved_capture_bindings();
        (self.places.iter())
            .filter(|place| place.is_known_to_be_owned())
            .any(|place| place.is_copy(copy) || !consumed.contains(&place.local()))
    }

    pub fn move_as_they_are_borrowed(&self) -> bool {
        (self.places.iter()).all(CapturedPlace::is_known_to_move_as_it_is_borrowed)
    }

    pub fn move_as_copies(&self, copy: &CopyRules) -> bool {
        self.places.iter().all(|place| place.moves_as_a_copy(copy))
    }

    pub fn met_types(&self) -> MetTypes<'l> {
        let captured = self.places.iter().map(CapturedPlace::root_type);
        MetTypes::new(self.closure, captured.collect())
    }
}
