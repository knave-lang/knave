use rustc_hash::FxHashSet;

use super::callback_input::CallbackInput;
use super::closure_uses::ClosureUse;
use super::definition_borrows::DefinitionBorrows;
use super::short_borrows::ShortBorrows;
use super::sought_borrow::SoughtBorrow;
use crate::core::BindingId;
use crate::ownership::regions::LendingClosures;
use crate::types::{PassedCall, TypedArgument, TypedLambda};

pub(super) struct ClosureNeeds<'n, 'e> {
    borrows: &'n DefinitionBorrows<'e>,
    lending: &'n LendingClosures,
    uses: Vec<ClosureUse<'e>>,
    tied: FxHashSet<BindingId>,
    refused: FxHashSet<BindingId>,
}

impl<'n, 'e> ClosureNeeds<'n, 'e> {
    pub(super) fn new(
        borrows: &'n DefinitionBorrows<'e>,
        lending: &'n LendingClosures,
        uses: Vec<ClosureUse<'e>>,
    ) -> Self {
        Self {
            borrows,
            lending,
            uses,
            tied: FxHashSet::default(),
            refused: FxHashSet::default(),
        }
    }

    pub(super) fn settled(mut self) -> (FxHashSet<BindingId>, FxHashSet<BindingId>) {
        while self.grows() {}
        (self.tied, self.refused)
    }

    fn grows(&mut self) -> bool {
        let known = self.tied.len();
        let (refused, tied): (Vec<BindingId>, Vec<BindingId>) = (self.uses.iter())
            .filter_map(|closure_use| self.needing(closure_use))
            .flat_map(|closure| self.lending.parameters_of(closure))
            .partition(|parameter| self.lending.meet(*parameter));
        self.refused.extend(refused);
        self.tied.extend(tied);
        self.tied.len() > known
    }

    fn needing(&self, closure_use: &ClosureUse<'e>) -> Option<&'e TypedLambda> {
        let (closure, needs_a_tie) = match closure_use {
            ClosureUse::Called(closure, arguments) => {
                (*closure, self.passes_a_short_borrow(closure, arguments))
            }
            ClosureUse::PassedToCall(closure, call, position) => (
                *closure,
                self.receives_a_short_borrow(closure, *call, *position),
            ),
            ClosureUse::Returned(closure) => (*closure, !self.borrows.shares_a_lifetime),
            ClosureUse::NeedsAnyLength(closure) => (*closure, true),
            ClosureUse::Held(closure) => (*closure, self.calls_a_held_function_with_one()),
            ClosureUse::HeldFunctionCalled(_) => return None,
        };
        needs_a_tie.then_some(closure)
    }

    fn passes_a_short_borrow(
        &self,
        closure: &'e TypedLambda,
        arguments: &'e [TypedArgument],
    ) -> bool {
        let lending = self.lending.parameters_of(closure);
        (closure.params.iter().zip(arguments))
            .filter(|(parameter, _)| lending.contains(&parameter.binding))
            .any(|(parameter, argument)| {
                self.search()
                    .argument(argument, &parameter.ty, SoughtBorrow::outermost())
            })
    }

    fn receives_a_short_borrow(
        &self,
        closure: &TypedLambda,
        call: PassedCall<'e>,
        callback: usize,
    ) -> bool {
        let lending = self.lending.parameters_of(closure);
        (closure.params.iter().enumerate())
            .filter(|(_, parameter)| lending.contains(&parameter.binding))
            .any(|(input, _)| {
                let passed = CallbackInput {
                    call,
                    callback,
                    input,
                };
                self.search().callback(passed, SoughtBorrow::outermost())
            })
    }

    fn calls_a_held_function_with_one(&self) -> bool {
        self.uses.iter().any(|closure_use| match closure_use {
            ClosureUse::HeldFunctionCalled(call) => (call.arguments.iter()).any(|argument| {
                self.search()
                    .argument(argument, &argument.value.ty, SoughtBorrow::outermost())
            }),
            _ => false,
        })
    }

    fn search(&self) -> ShortBorrows<'_, 'e> {
        ShortBorrows::new(self.borrows, &self.tied)
    }
}
