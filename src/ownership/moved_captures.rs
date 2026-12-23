use std::rc::Rc;

use super::bound_closure_kinds::BoundClosureKinds;
use super::captured_extent::CapturedExtent;
use super::captured_reads::{CapturedRead, CapturedReads};
use super::held_types::HeldTypes;
use super::matched_place::MatchedPlace;
use super::moved_capture::MovedCapture;
use super::moved_values::FieldPath;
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
        bound: &BoundClosureKinds,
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
        bound: &BoundClosureKinds,
    ) -> Vec<MovedCapture<'l>> {
        CapturedReads::of(closure)
            .into_iter()
            .filter_map(|captured| self.captured_part(captured))
            .filter(|(captured, part)| self.moves(captured, part, bound))
            .flat_map(|(captured, _)| self.moved_parts(captured))
            .collect()
    }

    fn moved_parts<'l>(&self, captured: CapturedRead<'l>) -> Vec<MovedCapture<'l>> {
        let CapturedRead {
            place,
            read,
            extent,
        } = captured;
        let path: FieldPath = place.path.iter().map(|label| label.name.clone()).collect();
        let place = Rc::new(place);
        self.moved_fields(&extent)
            .into_iter()
            .map(|field| MovedCapture {
                place: Rc::clone(&place),
                read,
                path: path.iter().cloned().chain(field).collect(),
            })
            .collect()
    }

    fn moved_fields(&self, extent: &CapturedExtent) -> Vec<FieldPath> {
        match extent {
            CapturedExtent::Whole => vec![FieldPath::new()],
            CapturedExtent::Updated => Vec::new(),
            CapturedExtent::Matched(matched) => {
                MatchedPlace::new(self.types, self.copy).tested_by(matched)
            }
        }
    }

    fn moves(&self, captured: &CapturedRead, part: &Type, bound: &BoundClosureKinds) -> bool {
        match part {
            Type::Function(..) => bound.is_owned(captured.place.root),
            _ => !Self::is_refused_in_a_returned_closure(part) && !self.copy.is_copy(part),
        }
    }

    fn is_refused_in_a_returned_closure(part: &Type) -> bool {
        matches!(part, Type::Mut(..))
    }

    fn captured_part<'l>(&self, captured: CapturedRead<'l>) -> Option<(CapturedRead<'l>, Type)> {
        let held = HeldTypes::new(self.types.structs());
        let root = captured.place.root_type.clone();
        let part =
            (captured.place.path.iter()).try_fold(root, |owner, label| held.at(&owner, label))?;
        Some((captured, part))
    }
}
