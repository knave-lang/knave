use std::rc::Rc;

use super::captured_extent::CapturedExtent;
use super::captured_reads::{CapturedRead, CapturedReads};
use super::matched_place::MatchedPlace;
use super::moved_capture::MovedCapture;
use super::moved_values::FieldPath;
use super::owned_bindings::OwnedBindings;
use super::part_types::PartTypes;
use super::possible_copies::PossibleCopies;
use crate::types::{CopyRules, Type, TypeDeclarations, TypedLambda};

#[derive(Clone, Copy)]
pub(super) struct MovedCaptures<'a> {
    copy: &'a CopyRules<'a>,
    types: &'a TypeDeclarations,
    closures: MovingClosures,
}

#[derive(Clone, Copy)]
enum MovingClosures {
    Marked,
    Returned,
}

impl<'a> MovedCaptures<'a> {
    pub(super) fn new(copy: &'a CopyRules<'a>, types: &'a TypeDeclarations) -> Self {
        Self {
            copy,
            types,
            closures: MovingClosures::Marked,
        }
    }

    pub(super) fn of_returned(copy: &'a CopyRules<'a>, types: &'a TypeDeclarations) -> Self {
        Self {
            copy,
            types,
            closures: MovingClosures::Returned,
        }
    }

    pub(super) fn when_made<'l>(
        &self,
        closure: &'l TypedLambda,
        bound: &OwnedBindings,
    ) -> Vec<MovedCapture<'l>> {
        if self.is_move(closure) {
            self.when_moved_into(closure, bound)
        } else {
            Vec::new()
        }
    }

    fn is_move(&self, closure: &TypedLambda) -> bool {
        match self.closures {
            MovingClosures::Marked => closure.facts.is_move,
            MovingClosures::Returned => true,
        }
    }

    fn when_moved_into<'l>(
        &self,
        closure: &'l TypedLambda,
        bound: &OwnedBindings,
    ) -> Vec<MovedCapture<'l>> {
        let copies = PossibleCopies::new(self.copy, self.types, bound);
        CapturedReads::of(closure)
            .into_iter()
            .filter_map(|captured| self.captured_part(captured))
            .filter(|(captured, part)| Self::moves(captured, part, &copies))
            .flat_map(|(captured, _)| self.moved_parts(captured, &copies))
            .collect()
    }

    fn moved_parts<'l>(
        &self,
        captured: CapturedRead<'l>,
        copies: &PossibleCopies,
    ) -> Vec<MovedCapture<'l>> {
        let CapturedRead {
            place,
            read,
            extent,
        } = captured;
        let path: FieldPath = place.path.iter().map(|label| label.name.clone()).collect();
        let may_copy = |part: &Type| copies.may_copy(part, place.root);
        let fields = self.moved_fields(&extent, may_copy);
        let place = Rc::new(place);
        fields
            .into_iter()
            .map(|field| {
                let path = path.iter().cloned().chain(field).collect();
                MovedCapture::new(Rc::clone(&place), read, path)
            })
            .collect()
    }

    fn moved_fields(
        &self,
        extent: &CapturedExtent,
        may_copy: impl Fn(&Type) -> bool,
    ) -> Vec<FieldPath> {
        match extent {
            CapturedExtent::Whole => vec![FieldPath::new()],
            CapturedExtent::Updated => Vec::new(),
            CapturedExtent::Matched(matched) if matched.value.ty.is_reference() => {
                vec![FieldPath::new()]
            }
            CapturedExtent::Matched(matched) => {
                MatchedPlace::of(matched, self.types).taken_when_tested(may_copy)
            }
        }
    }

    fn moves(captured: &CapturedRead, part: &Type, copies: &PossibleCopies) -> bool {
        !Self::is_refused_in_a_returned_closure(part) && !copies.may_copy(part, captured.place.root)
    }

    fn is_refused_in_a_returned_closure(part: &Type) -> bool {
        matches!(part, Type::Mut(..))
    }

    fn captured_part<'l>(&self, captured: CapturedRead<'l>) -> Option<(CapturedRead<'l>, Type)> {
        let held = PartTypes::new(self.types);
        let root = captured.place.root_type.clone();
        let part =
            (captured.place.path.iter()).try_fold(root, |owner, label| held.at(&owner, label))?;
        Some((captured, part))
    }
}
