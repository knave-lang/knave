use crate::core::FieldSpelling;
use crate::types::{
    Borrow, CopyRules, FieldPlace, PassedCall, Type, TypedArgument, TypedExpr, TypedMatch,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReadUsage {
    Move,
    MayMove,
    Borrow,
}

impl ReadUsage {
    pub fn of_argument(argument: &TypedArgument) -> Self {
        let owned = argument.borrow == Borrow::None && !matches!(argument.value.ty, Type::Ref(..));
        if owned {
            ReadUsage::Move
        } else {
            ReadUsage::Borrow
        }
    }

    pub fn of_the_value_of(self, control_form: &TypedExpr) -> Self {
        if control_form.ty.is_reference() {
            self
        } else {
            ReadUsage::Move
        }
    }

    pub fn of_scrutinee(matched: &TypedMatch, copy: &CopyRules) -> Self {
        let matches_call_result = PassedCall::of(&matched.value).is_some();
        if matches_call_result || Self::binds_owned_part(matched, copy) {
            ReadUsage::Move
        } else {
            ReadUsage::Borrow
        }
    }

    fn binds_owned_part(matched: &TypedMatch, copy: &CopyRules) -> bool {
        matched
            .arms
            .iter()
            .flat_map(|arm| arm.pattern.binders())
            .any(|binder| !copy.is_copy(&binder.ty))
    }

    pub fn moves_field(self, read: &TypedExpr, place: &FieldPlace, copy: &CopyRules) -> bool {
        self.may_move_field(read, place) && !copy.is_copy(&read.ty)
    }

    pub fn may_move_field(self, read: &TypedExpr, place: &FieldPlace) -> bool {
        let shared = |ty: &Type| matches!(ty, Type::Ref(..));
        let reads_pair_part = place
            .path
            .last()
            .is_some_and(|label| matches!(label.spelling, FieldSpelling::Pair(_)));
        self != ReadUsage::Borrow
            && reads_pair_part
            && !shared(place.root_type)
            && !shared(&read.ty)
    }
}
