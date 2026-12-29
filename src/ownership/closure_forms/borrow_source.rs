use super::borrow_depth::BorrowDepth;
use super::borrow_layers::BorrowLayers;
use super::call_borrows::CallBorrows;
use super::callback_input::CallbackInput;
use super::passage::Passage;
use super::passed_argument::PassedArgument;
use super::stored_argument::StoredArgument;
use crate::types::{Type, TypedExpr};

#[derive(Clone, Copy)]
pub(super) enum BorrowSource<'e> {
    Definition,
    Value(&'e TypedExpr, &'e Type),
    Argument(PassedArgument<'e>),
    Stored(StoredArgument<'e>),
    Callback(CallbackInput<'e>),
    Closure,
    AnyCaller,
}

impl BorrowSource<'_> {
    pub(super) fn may_lend(&self, depth: BorrowDepth, layers: BorrowLayers) -> bool {
        match self {
            Self::Stored(stored) => stored.argument().may_hold_a_borrow(depth, layers),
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
