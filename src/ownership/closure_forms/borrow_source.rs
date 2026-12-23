use super::borrow_depth::BorrowDepth;
use super::borrow_layers::BorrowLayers;
use super::call_borrows::CallBorrows;
use super::callback_input::CallbackInput;
use super::passage::Passage;
use super::stored_argument::StoredArgument;
use crate::types::{Type, TypedArgument, TypedExpr};

#[derive(Clone, Copy)]
pub(super) enum BorrowSource<'e> {
    Definition,
    Value(&'e TypedExpr, &'e Type),
    Argument(&'e TypedArgument, &'e Type),
    Stored(StoredArgument<'e>),
    Callback(CallbackInput<'e>),
    Closure,
    AnyCaller,
}

impl BorrowSource<'_> {
    pub(super) fn may_lend(&self, depth: BorrowDepth, layers: BorrowLayers) -> bool {
        match self {
            Self::Stored(stored) => layers.hold_a_borrow_as_passed(stored.argument(), depth),
            _ => true,
        }
    }

    pub(super) fn passage(&self, calls: &CallBorrows) -> Passage {
        match self {
            Self::Stored(stored) => calls.passage_of_stored(*stored),
            _ => Passage::Certain,
        }
    }
}
