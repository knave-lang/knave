use crate::core::{BorrowedArguments, FieldSpelling};
use crate::types::{Borrow, CopyRules, FieldPlace, Type, TypedArgument, TypedExpr};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReadUsage {
    Move,
    Borrow,
}

impl ReadUsage {
    pub fn of_template_argument(
        borrowed: &BorrowedArguments,
        position: usize,
        argument: &TypedArgument,
    ) -> Self {
        if borrowed.contains(position) {
            ReadUsage::Borrow
        } else {
            Self::of_argument(argument)
        }
    }

    pub fn of_argument(argument: &TypedArgument) -> Self {
        let owned = argument.borrow == Borrow::None && !matches!(argument.value.ty, Type::Ref(..));
        if owned {
            ReadUsage::Move
        } else {
            ReadUsage::Borrow
        }
    }

    pub fn moves_field(self, read: &TypedExpr, place: &FieldPlace, copy: &CopyRules) -> bool {
        let shared = |ty: &Type| matches!(ty, Type::Ref(..));
        let reads_pair_part = place
            .path
            .last()
            .is_some_and(|label| matches!(label.spelling, FieldSpelling::Pair(_)));
        self == ReadUsage::Move
            && reads_pair_part
            && !shared(place.root_type)
            && !shared(&read.ty)
            && !copy.is_copy(&read.ty)
    }
}
