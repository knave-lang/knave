use std::rc::Rc;

use super::captured_extent::CapturedExtent;
use super::captured_part::CapturedPart;
use super::captured_reads::{CapturedRead, CapturedReads};
use super::matched_place::MatchedPlace;
use super::moved_capture::MovedCapture;
use super::moved_values::FieldPath;
use super::owned_bindings::OwnedBindings;
use super::part_types::PartTypes;
use super::possible_copies::PossibleCopies;
use super::typed_part::TypedPart;
use super::undivided_value::UndividedValue;
use super::undivided_values::UndividedValues;
use crate::types::{CopyRules, FieldPlace, Type, TypedLambda};

#[derive(Clone, Copy)]
pub(super) struct MovedCaptures<'a> {
    copy: &'a CopyRules<'a>,
    undivided: &'a UndividedValues<'a>,
    closures: MovingClosures,
}

#[derive(Clone, Copy)]
enum MovingClosures {
    Marked,
    Returned,
}

impl<'a> MovedCaptures<'a> {
    pub(super) fn new(copy: &'a CopyRules<'a>, undivided: &'a UndividedValues<'a>) -> Self {
        Self {
            copy,
            undivided,
            closures: MovingClosures::Marked,
        }
    }

    pub(super) fn of_returned(copy: &'a CopyRules<'a>, undivided: &'a UndividedValues<'a>) -> Self {
        Self {
            copy,
            undivided,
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
            MovingClosures::Marked => closure.facts.is_move(),
            MovingClosures::Returned => true,
        }
    }

    fn when_moved_into<'l>(
        &self,
        closure: &'l TypedLambda,
        bound: &OwnedBindings,
    ) -> Vec<MovedCapture<'l>> {
        let copies = PossibleCopies::new(self.copy, self.undivided.types(), bound);
        CapturedReads::of(closure)
            .into_iter()
            .filter_map(|captured| self.captured_part(captured))
            .filter(|(captured, part)| Self::moves(captured, part, &copies))
            .flat_map(|(captured, part)| self.moved_parts(captured, part, &copies))
            .collect()
    }

    fn moved_parts<'l>(
        &self,
        captured: CapturedRead<'l>,
        captured_type: Type,
        copies: &PossibleCopies,
    ) -> Vec<MovedCapture<'l>> {
        let CapturedRead {
            place,
            read,
            extent,
        } = captured;
        let may_copy = |part: &Type| copies.may_copy(part, place.root);
        let taken = self.taken_parts(&extent, captured_type, may_copy);
        let place = Rc::new(place);
        taken
            .into_iter()
            .map(|taken| {
                let undivided = self.undivided.around_part(&place, read, &taken.path);
                let part = CapturedPart {
                    path: Self::moved_path(&place, taken.path, undivided.as_ref()),
                    undivided,
                    is_decided: !copies.may_copy_for_some_types(&taken.part_type, place.root),
                };
                MovedCapture::new(Rc::clone(&place), read, part)
            })
            .collect()
    }

    fn moved_path(
        place: &FieldPlace,
        taken: FieldPath,
        undivided: Option<&UndividedValue>,
    ) -> FieldPath {
        let names = place.path.iter().map(|label| label.name.clone());
        let mut path: FieldPath = names.chain(taken).collect();
        if let Some(value) = undivided {
            path.truncate(value.depth);
        }
        path
    }

    fn taken_parts(
        &self,
        extent: &CapturedExtent,
        captured_type: Type,
        may_copy: impl Fn(&Type) -> bool,
    ) -> Vec<TypedPart> {
        let whole = TypedPart {
            path: FieldPath::new(),
            part_type: captured_type,
        };
        match extent {
            CapturedExtent::Whole => vec![whole],
            CapturedExtent::Updated(_) => Vec::new(),
            CapturedExtent::Matched(matched) if matched.value.ty.is_reference() => vec![whole],
            CapturedExtent::Matched(matched) => {
                MatchedPlace::of(matched, self.undivided.types()).taken_when_tested(may_copy)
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
        let held = PartTypes::new(self.undivided.types());
        let root = captured.place.root_type.clone();
        let part =
            (captured.place.path.iter()).try_fold(root, |owner, label| held.at(&owner, label))?;
        Some((captured, part))
    }
}
