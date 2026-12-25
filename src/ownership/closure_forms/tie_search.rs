use rustc_hash::FxHashSet;

use super::borrow_question::BorrowQuestion;
use super::callback_input::CallbackInput;
use super::definition_borrows::DefinitionBorrows;
use super::lending_closure_use::LendingClosureUse;
use super::passed_argument::PassedArgument;
use super::short_borrow_search::ShortBorrowSearch;
use super::sought_borrow::SoughtBorrow;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedArgument, TypedLambda};

pub(super) struct TieSearch<'s, 'e> {
    borrows: &'s DefinitionBorrows<'e>,
    search: ShortBorrowSearch<'s, 'e>,
}

impl<'s, 'e> TieSearch<'s, 'e> {
    pub(super) fn new(
        borrows: &'s DefinitionBorrows<'e>,
        tied: &'s FxHashSet<BindingId>,
        question: BorrowQuestion<'e>,
    ) -> Self {
        Self {
            borrows,
            search: ShortBorrowSearch::new(borrows, tied, question),
        }
    }

    pub(super) fn closure_to_tie(
        &mut self,
        closure_use: &LendingClosureUse<'e>,
        uses: &[LendingClosureUse<'e>],
    ) -> Option<&'e TypedLambda> {
        match closure_use {
            LendingClosureUse::Returned(closure) => {
                (!self.borrows.shares_a_lifetime).then_some(*closure)
            }
            LendingClosureUse::NeedsAnyLength(closure) => Some(*closure),
            _ => self.closure_that_receives_one(closure_use, uses),
        }
    }

    pub(super) fn closure_that_receives_one(
        &mut self,
        closure_use: &LendingClosureUse<'e>,
        uses: &[LendingClosureUse<'e>],
    ) -> Option<&'e TypedLambda> {
        let (closure, receives_one) = match closure_use {
            LendingClosureUse::Called(closure, arguments) => {
                (*closure, self.passes_a_short_borrow(closure, arguments))
            }
            LendingClosureUse::PassedToCall(closure, call, position) => (
                *closure,
                self.receives_a_short_borrow(closure, *call, *position),
            ),
            LendingClosureUse::Held(closure) => {
                (*closure, self.passes_one_to_a_held_function(uses))
            }
            LendingClosureUse::Returned(_)
            | LendingClosureUse::NeedsAnyLength(_)
            | LendingClosureUse::HeldFunctionCalled(_) => return None,
        };
        receives_one.then_some(closure)
    }

    fn passes_a_short_borrow(
        &mut self,
        closure: &'e TypedLambda,
        arguments: &'e [TypedArgument],
    ) -> bool {
        (closure.params.iter().zip(arguments))
            .filter(|(parameter, _)| self.borrows.long_lived.contains(&parameter.binding))
            .any(|(parameter, argument)| {
                let passed = PassedArgument::bound_to(parameter, argument);
                (self.search.argument(passed, SoughtBorrow::OUTERMOST)).is_short
            })
    }

    fn receives_a_short_borrow(
        &mut self,
        closure: &TypedLambda,
        call: PassedCall<'e>,
        callback: usize,
    ) -> bool {
        (closure.params.iter().enumerate())
            .filter(|(_, parameter)| self.borrows.long_lived.contains(&parameter.binding))
            .any(|(input, _)| {
                let passed = CallbackInput {
                    call,
                    callback,
                    input,
                };
                self.search
                    .callback(passed, SoughtBorrow::OUTERMOST)
                    .is_short
            })
    }

    fn passes_one_to_a_held_function(&mut self, uses: &[LendingClosureUse<'e>]) -> bool {
        uses.iter().any(|closure_use| match closure_use {
            LendingClosureUse::HeldFunctionCalled(call) => (0..call.arguments.len())
                .filter_map(|position| PassedArgument::in_call(*call, position))
                .any(|passed| (self.search.argument(passed, SoughtBorrow::OUTERMOST)).is_short),
            _ => false,
        })
    }
}
